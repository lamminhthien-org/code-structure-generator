mod resolver;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use csg_core::{
    BusinessRule, DiscoveredFile, ExportKind, ExportRecord, FileNode, ImportRecord, Language,
    LanguageAnalyzer, Span, SymbolKind, SymbolNode, SymbolRef, Visibility,
};
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Expr, ImplItem, Item, UseTree, Visibility as SynVisibility};

use crate::resolver::{CrateResolver, WorkspaceCache};

/// Static analyzer for Rust (`.rs`) source files using `syn`.
#[derive(Debug, Default)]
pub struct RustAnalyzer {
    workspace_cache: Mutex<HashMap<PathBuf, Arc<WorkspaceCache>>>,
}

impl RustAnalyzer {
    pub fn new() -> Self {
        Self::default()
    }

    fn get_or_init_cache(&self, root: &Path) -> Arc<WorkspaceCache> {
        let mut cache = self
            .workspace_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(entry) = cache.get(root) {
            return Arc::clone(entry);
        }
        let entry = Arc::new(WorkspaceCache::new(root));
        cache.insert(root.to_path_buf(), Arc::clone(&entry));
        entry
    }
}

impl LanguageAnalyzer for RustAnalyzer {
    fn supports(&self, lang: Language) -> bool {
        lang == Language::Rust
    }

    fn analyze_file(&self, root: &Path, file: &DiscoveredFile) -> Result<FileNode, String> {
        let source = fs::read_to_string(&file.abs_path)
            .map_err(|e| format!("Failed to read '{}': {e}", file.abs_path.display()))?;
        let line_count = source.lines().count();

        let syntax = syn::parse_file(&source)
            .map_err(|e| format!("Failed to parse Rust file '{}': {e}", file.rel_path))?;

        let cache = self.get_or_init_cache(root);
        let resolver = CrateResolver::with_cache(cache, &file.abs_path);

        let mut imports = Vec::new();
        let mut exports = Vec::new();
        let mut import_map: HashMap<String, String> = HashMap::new();

        // First pass: collect imports (`mod` and `use`) and exports so `import_map` is ready
        // when walking function/method bodies for references.
        collect_imports_and_exports(
            &syntax.items,
            &resolver,
            &mut imports,
            &mut exports,
            &mut import_map,
        );

        // Second pass: collect symbols and body references.
        let mut symbols = Vec::new();
        collect_symbols(
            &syntax.items,
            &file.id,
            &resolver,
            &import_map,
            &mut symbols,
        );

        // Third pass: collect business rules from `#[test]` functions (including nested `mod tests`).
        let mut business_rules = Vec::new();
        let mut suite_stack = Vec::new();
        collect_rust_business_rules(
            &syntax.items,
            &file.id,
            &resolver,
            &import_map,
            &mut suite_stack,
            &mut business_rules,
        );

        Ok(FileNode {
            id: file.id.clone(),
            rel_path: file.rel_path.clone(),
            abs_path: file.abs_path.to_string_lossy().into_owned(),
            language: file.language,
            size_bytes: file.size_bytes,
            line_count,
            imports,
            exports,
            symbols,
            business_rules,
        })
    }
}

struct FlattenedUse {
    segments: Vec<String>,
    imported_name: String,
    local_name: Option<String>,
    is_glob: bool,
    line: usize,
}

fn flatten_use_tree(tree: &UseTree, prefix: &mut Vec<String>, out: &mut Vec<FlattenedUse>) {
    match tree {
        UseTree::Path(p) => {
            prefix.push(p.ident.to_string());
            flatten_use_tree(&p.tree, prefix, out);
            prefix.pop();
        }
        UseTree::Name(n) => {
            let name = n.ident.to_string();
            let mut segments = prefix.clone();
            let imported_name = if name == "self" {
                segments.last().cloned().unwrap_or_else(|| "self".to_string())
            } else {
                segments.push(name.clone());
                name
            };
            out.push(FlattenedUse {
                segments,
                imported_name,
                local_name: None,
                is_glob: false,
                line: n.span().start().line,
            });
        }
        UseTree::Rename(r) => {
            let orig = r.ident.to_string();
            let alias = r.rename.to_string();
            let mut segments = prefix.clone();
            let imported_name = if orig == "self" {
                segments.last().cloned().unwrap_or_else(|| "self".to_string())
            } else {
                segments.push(orig.clone());
                orig
            };
            out.push(FlattenedUse {
                segments,
                imported_name,
                local_name: Some(alias),
                is_glob: false,
                line: r.span().start().line,
            });
        }
        UseTree::Glob(g) => {
            let mut segments = prefix.clone();
            segments.push("*".to_string());
            out.push(FlattenedUse {
                segments,
                imported_name: "*".to_string(),
                local_name: None,
                is_glob: true,
                line: g.span().start().line,
            });
        }
        UseTree::Group(g) => {
            for item in &g.items {
                flatten_use_tree(item, prefix, out);
            }
        }
    }
}

fn collect_imports_and_exports(
    items: &[Item],
    resolver: &CrateResolver,
    imports: &mut Vec<ImportRecord>,
    exports: &mut Vec<ExportRecord>,
    import_map: &mut HashMap<String, String>,
) {
    for item in items {
        match item {
            Item::Mod(item_mod) => {
                let name = item_mod.ident.to_string();
                let line = item_mod.span().start().line;
                if item_mod.content.is_none() {
                    let resolved = resolver.resolve_mod(&name);
                    if let Some(ref file_id) = resolved {
                        import_map.insert(name.clone(), file_id.clone());
                    }
                    imports.push(ImportRecord {
                        raw_specifier: format!("mod {name}"),
                        resolved_file_id: resolved,
                        external_package: None,
                        imported_names: vec![name.clone()],
                        is_type_only: false,
                        is_dynamic: false,
                        line,
                    });
                }
                if is_public(&item_mod.vis) {
                    exports.push(ExportRecord {
                        name,
                        local_name: None,
                        kind: ExportKind::Named,
                        reexport_source: None,
                        line,
                    });
                }
            }
            Item::Use(item_use) => {
                let is_pub = is_public(&item_use.vis);
                let mut flattened = Vec::new();
                let mut prefix = Vec::new();
                flatten_use_tree(&item_use.tree, &mut prefix, &mut flattened);

                for entry in flattened {
                    let raw_specifier = entry.segments.join("::");
                    let resolved = resolver.resolve_use_segments(&entry.segments);

                    if let Some(ref file_id) = resolved.resolved_file_id {
                        if !entry.is_glob {
                            let binding = entry
                                .local_name
                                .as_deref()
                                .unwrap_or(&entry.imported_name);
                            import_map.insert(binding.to_string(), file_id.clone());
                        }
                    }

                    imports.push(ImportRecord {
                        raw_specifier: raw_specifier.clone(),
                        resolved_file_id: resolved.resolved_file_id.clone(),
                        external_package: resolved.external_package.clone(),
                        imported_names: vec![entry.imported_name.clone()],
                        is_type_only: false,
                        is_dynamic: false,
                        line: entry.line,
                    });

                    if is_pub {
                        let reexport_source = resolved
                            .resolved_file_id
                            .or(Some(raw_specifier));
                        if entry.is_glob {
                            exports.push(ExportRecord {
                                name: "*".to_string(),
                                local_name: None,
                                kind: ExportKind::Wildcard,
                                reexport_source,
                                line: entry.line,
                            });
                        } else {
                            let (export_name, local_name) = match entry.local_name {
                                Some(alias) => (alias, Some(entry.imported_name)),
                                None => (entry.imported_name, None),
                            };
                            exports.push(ExportRecord {
                                name: export_name,
                                local_name,
                                kind: ExportKind::ReExport,
                                reexport_source,
                                line: entry.line,
                            });
                        }
                    }
                }
            }
            Item::Fn(f) if is_public(&f.vis) => {
                exports.push(named_export(f.sig.ident.to_string(), f.span().start().line));
            }
            Item::Struct(s) if is_public(&s.vis) => {
                exports.push(named_export(s.ident.to_string(), s.span().start().line));
            }
            Item::Enum(e) if is_public(&e.vis) => {
                exports.push(named_export(e.ident.to_string(), e.span().start().line));
            }
            Item::Trait(t) if is_public(&t.vis) => {
                exports.push(named_export(t.ident.to_string(), t.span().start().line));
            }
            Item::Type(t) if is_public(&t.vis) => {
                exports.push(named_export(t.ident.to_string(), t.span().start().line));
            }
            Item::Const(c) if is_public(&c.vis) => {
                exports.push(named_export(c.ident.to_string(), c.span().start().line));
            }
            _ => {}
        }
    }
}

fn collect_symbols(
    items: &[Item],
    file_id: &str,
    resolver: &CrateResolver,
    import_map: &HashMap<String, String>,
    symbols: &mut Vec<SymbolNode>,
) {
    for item in items {
        match item {
            Item::Fn(f) => {
                let name = f.sig.ident.to_string();
                let vis = map_visibility(&f.vis);
                let signature = format_signature(&f.vis, &f.sig);
                let references = extract_references(&f.block, resolver, import_map);
                symbols.push(SymbolNode {
                    id: format!("{file_id}::{name}"),
                    name,
                    kind: SymbolKind::Function,
                    visibility: vis,
                    signature,
                    span: to_span(f.span()),
                    references,
                });
            }
            Item::Impl(imp) => {
                let self_ty = compact_tokens(&imp.self_ty);
                for impl_item in &imp.items {
                    if let ImplItem::Fn(method) = impl_item {
                        let method_name = method.sig.ident.to_string();
                        let vis = map_visibility(&method.vis);
                        let signature = format_signature(&method.vis, &method.sig);
                        let references = extract_references(&method.block, resolver, import_map);
                        symbols.push(SymbolNode {
                            id: format!("{file_id}::{self_ty}::{method_name}"),
                            name: method_name,
                            kind: SymbolKind::Method,
                            visibility: vis,
                            signature,
                            span: to_span(method.span()),
                            references,
                        });
                    }
                }
            }
            Item::Struct(s) => {
                let name = s.ident.to_string();
                let vis_prefix = visibility_prefix(&s.vis);
                let generics = compact_tokens(&s.generics);
                let signature = format!("{vis_prefix}struct {name}{generics}");
                symbols.push(SymbolNode {
                    id: format!("{file_id}::{name}"),
                    name,
                    kind: SymbolKind::Struct,
                    visibility: map_visibility(&s.vis),
                    signature,
                    span: to_span(s.span()),
                    references: Vec::new(),
                });
            }
            Item::Enum(e) => {
                let name = e.ident.to_string();
                let vis_prefix = visibility_prefix(&e.vis);
                let generics = compact_tokens(&e.generics);
                let signature = format!("{vis_prefix}enum {name}{generics}");
                symbols.push(SymbolNode {
                    id: format!("{file_id}::{name}"),
                    name,
                    kind: SymbolKind::Enum,
                    visibility: map_visibility(&e.vis),
                    signature,
                    span: to_span(e.span()),
                    references: Vec::new(),
                });
            }
            Item::Trait(t) => {
                let name = t.ident.to_string();
                let vis_prefix = visibility_prefix(&t.vis);
                let generics = compact_tokens(&t.generics);
                let signature = format!("{vis_prefix}trait {name}{generics}");
                symbols.push(SymbolNode {
                    id: format!("{file_id}::{name}"),
                    name,
                    kind: SymbolKind::Trait,
                    visibility: map_visibility(&t.vis),
                    signature,
                    span: to_span(t.span()),
                    references: Vec::new(),
                });
            }
            Item::Type(t) => {
                let name = t.ident.to_string();
                let vis_prefix = visibility_prefix(&t.vis);
                let generics = compact_tokens(&t.generics);
                let ty = compact_tokens(&t.ty);
                let signature = format!("{vis_prefix}type {name}{generics} = {ty}");
                symbols.push(SymbolNode {
                    id: format!("{file_id}::{name}"),
                    name,
                    kind: SymbolKind::TypeAlias,
                    visibility: map_visibility(&t.vis),
                    signature,
                    span: to_span(t.span()),
                    references: Vec::new(),
                });
            }
            Item::Const(c) => {
                let name = c.ident.to_string();
                let vis_prefix = visibility_prefix(&c.vis);
                let ty = compact_tokens(&c.ty);
                let signature = format!("{vis_prefix}const {name}: {ty}");
                symbols.push(SymbolNode {
                    id: format!("{file_id}::{name}"),
                    name,
                    kind: SymbolKind::Const,
                    visibility: map_visibility(&c.vis),
                    signature,
                    span: to_span(c.span()),
                    references: Vec::new(),
                });
            }
            Item::Mod(m) => {
                let name = m.ident.to_string();
                let vis_prefix = visibility_prefix(&m.vis);
                let signature = format!("{vis_prefix}mod {name}");
                symbols.push(SymbolNode {
                    id: format!("{file_id}::{name}"),
                    name,
                    kind: SymbolKind::Module,
                    visibility: map_visibility(&m.vis),
                    signature,
                    span: to_span(m.span()),
                    references: Vec::new(),
                });
            }
            _ => {}
        }
    }
}

struct BodyRefVisitor<'a> {
    resolver: &'a CrateResolver,
    import_map: &'a HashMap<String, String>,
    refs: Vec<SymbolRef>,
    seen: HashSet<(String, Option<String>, usize, bool)>,
}

impl<'a> BodyRefVisitor<'a> {
    fn record_path(&mut self, path: &syn::Path, line: usize, is_call: bool) {
        let segments: Vec<String> = path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect();
        if segments.is_empty() {
            return;
        }

        let target_name = segments.last().cloned().unwrap_or_default();
        let target_file_id = if segments.len() == 1 {
            self.import_map.get(&segments[0]).cloned()
        } else {
            let first = segments[0].as_str();
            if matches!(first, "crate" | "super" | "self") {
                self.resolver.resolve_use_segments(&segments).resolved_file_id
            } else {
                self.import_map.get(first).cloned().or_else(|| {
                    self.resolver.resolve_use_segments(&segments).resolved_file_id
                })
            }
        };

        if self
            .seen
            .insert((target_name.clone(), target_file_id.clone(), line, is_call))
        {
            self.refs.push(SymbolRef {
                target_name,
                target_file_id,
                target_symbol_id: None,
                line,
                is_call,
            });
        }
    }
}

impl<'ast> Visit<'ast> for BodyRefVisitor<'_> {
    fn visit_expr_call(&mut self, node: &'ast syn::ExprCall) {
        if let Expr::Path(expr_path) = node.func.as_ref() {
            self.record_path(&expr_path.path, expr_path.span().start().line, true);
        } else {
            self.visit_expr(&node.func);
        }
        for arg in &node.args {
            self.visit_expr(arg);
        }
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        let target_name = node.method.to_string();
        let line = node.method.span().start().line;
        if self.seen.insert((target_name.clone(), None, line, true)) {
            self.refs.push(SymbolRef {
                target_name,
                target_file_id: None,
                target_symbol_id: None,
                line,
                is_call: true,
            });
        }
        self.visit_expr(&node.receiver);
        for arg in &node.args {
            self.visit_expr(arg);
        }
    }

    fn visit_expr_path(&mut self, node: &'ast syn::ExprPath) {
        self.record_path(&node.path, node.span().start().line, false);
        visit::visit_expr_path(self, node);
    }
}

fn extract_references(
    block: &syn::Block,
    resolver: &CrateResolver,
    import_map: &HashMap<String, String>,
) -> Vec<SymbolRef> {
    let mut visitor = BodyRefVisitor {
        resolver,
        import_map,
        refs: Vec::new(),
        seen: HashSet::new(),
    };
    visitor.visit_block(block);
    visitor.refs
}

fn is_public(vis: &SynVisibility) -> bool {
    matches!(vis, SynVisibility::Public(_))
}

fn map_visibility(vis: &SynVisibility) -> Visibility {
    match vis {
        SynVisibility::Public(_) => Visibility::Public,
        SynVisibility::Restricted(r) if r.path.is_ident("crate") => Visibility::Crate,
        _ => Visibility::Private,
    }
}

fn visibility_prefix(vis: &SynVisibility) -> String {
    match vis {
        SynVisibility::Public(_) => "pub ".to_string(),
        SynVisibility::Restricted(r) => format!("pub({}) ", compact_tokens(&r.path)),
        SynVisibility::Inherited => String::new(),
    }
}

fn format_signature(vis: &SynVisibility, sig: &syn::Signature) -> String {
    let prefix = visibility_prefix(vis);
    format!("{prefix}{}", compact_tokens(sig))
}

fn compact_tokens<T: ToTokens>(node: &T) -> String {
    node.to_token_stream()
        .to_string()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn named_export(name: String, line: usize) -> ExportRecord {
    ExportRecord {
        name,
        local_name: None,
        kind: ExportKind::Named,
        reexport_source: None,
        line,
    }
}

fn to_span(span: proc_macro2::Span) -> Span {
    Span {
        start_line: span.start().line,
        end_line: span.end().line,
    }
}

fn is_rust_test_fn(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path()
            .segments
            .last()
            .map(|seg| {
                let ident = seg.ident.to_string();
                ident == "test" || ident == "rstest"
            })
            .unwrap_or(false)
    })
}

fn humanize_rust_test_name(raw: &str) -> String {
    let trimmed = raw.strip_prefix("test_").unwrap_or(raw);
    trimmed.replace('_', " ")
}

fn is_rust_test_noise(name: &str) -> bool {
    matches!(
        name,
        "assert"
            | "assert_eq"
            | "assert_ne"
            | "debug_assert"
            | "vec"
            | "format"
            | "println"
            | "eprintln"
            | "panic"
            | "unwrap"
            | "expect"
            | "clone"
            | "to_string"
            | "to_owned"
            | "into"
            | "from"
            | "as_str"
            | "as_deref"
            | "len"
            | "is_empty"
            | "iter"
            | "into_iter"
            | "collect"
            | "push"
            | "insert"
            | "get"
            | "contains"
            | "any"
            | "all"
            | "find"
            | "map"
            | "filter"
            | "ok"
            | "err"
            | "is_ok"
            | "is_err"
            | "is_some"
            | "is_none"
            | "Some"
            | "None"
            | "Ok"
            | "Err"
            | "Vec"
            | "String"
            | "PathBuf"
            | "Path"
            | "HashMap"
            | "HashSet"
            | "BTreeMap"
            | "BTreeSet"
            | "Default"
            | "default"
            | "new"
    )
}

fn collect_rust_business_rules(
    items: &[Item],
    file_id: &str,
    resolver: &CrateResolver,
    import_map: &HashMap<String, String>,
    suite_stack: &mut Vec<String>,
    rules: &mut Vec<BusinessRule>,
) {
    for item in items {
        match item {
            Item::Fn(f) if is_rust_test_fn(&f.attrs) => {
                let raw_name = f.sig.ident.to_string();
                let name = humanize_rust_test_name(&raw_name);
                let span = to_span(f.span());
                let refs = extract_references(&f.block, resolver, import_map);
                let mut exercised: BTreeSet<String> = BTreeSet::new();
                for r in refs {
                    if r.is_call && !is_rust_test_noise(&r.target_name) {
                        exercised.insert(r.target_name);
                    }
                }
                let suite_prefix = if suite_stack.is_empty() {
                    String::new()
                } else {
                    format!("{}::", suite_stack.join("::"))
                };
                rules.push(BusinessRule {
                    id: format!("{file_id}::{suite_prefix}{raw_name}"),
                    name,
                    suite: suite_stack.clone(),
                    file_id: file_id.to_string(),
                    span,
                    framework: "rust-test".to_string(),
                    exercised_symbols: exercised.into_iter().collect(),
                });
            }
            Item::Mod(m) => {
                if let Some((_, inner_items)) = &m.content {
                    suite_stack.push(m.ident.to_string());
                    collect_rust_business_rules(
                        inner_items,
                        file_id,
                        resolver,
                        import_map,
                        suite_stack,
                        rules,
                    );
                    suite_stack.pop();
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempProject {
        root: PathBuf,
    }

    impl TempProject {
        fn new(name: &str) -> Self {
            let id = COUNTER.fetch_add(1, Ordering::SeqCst);
            let root = std::env::temp_dir().join(format!(
                "csg_rust_analyzer_test_{name}_{}_{id}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).expect("create temp project dir");
            Self { root }
        }

        fn write(&self, rel: &str, content: &str) -> DiscoveredFile {
            let abs = self.root.join(rel);
            if let Some(parent) = abs.parent() {
                fs::create_dir_all(parent).expect("create parent dirs");
            }
            fs::write(&abs, content).expect("write fixture file");
            let size_bytes = content.len() as u64;
            DiscoveredFile {
                id: rel.to_string(),
                rel_path: rel.to_string(),
                abs_path: abs,
                language: Language::Rust,
                size_bytes,
            }
        }
    }

    impl Drop for TempProject {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn supports_only_rust() {
        let analyzer = RustAnalyzer::new();
        assert!(analyzer.supports(Language::Rust));
        assert!(!analyzer.supports(Language::TypeScript));
        assert!(!analyzer.supports(Language::JavaScript));
    }

    #[test]
    fn analyzes_modules_imports_exports_symbols_and_references() {
        let proj = TempProject::new("multi_file");
        proj.write(
            "Cargo.toml",
            r#"[package]
name = "demo-crate"
version = "0.1.0"
edition = "2021"
"#,
        );

        let lib_file = proj.write(
            "src/lib.rs",
            r#"pub mod foo;
mod bar;

use crate::foo::{helper, Widget as W};
use serde::Serialize;

pub use crate::bar::run_bar;
pub use crate::foo::*;

pub const VERSION: &str = "1.0";
pub type WidgetAlias = W;

pub struct App {
    pub count: usize,
}

impl App {
    pub fn start(&self) -> usize {
        let v = helper();
        self.finish(v)
    }

    pub(crate) fn finish(&self, x: usize) -> usize {
        bar::run_bar(x)
    }
}

pub enum Mode {
    Fast,
}

pub trait Runner {
    fn run(&self);
}
"#,
        );

        let foo_file = proj.write(
            "src/foo.rs",
            r#"pub struct Widget;

pub fn helper() -> usize {
    42
}
"#,
        );

        let bar_file = proj.write(
            "src/bar/mod.rs",
            r#"use super::foo::helper;

pub fn run_bar(x: usize) -> usize {
    x + helper()
}
"#,
        );

        let analyzer = RustAnalyzer::new();
        let lib_node = analyzer.analyze_file(&proj.root, &lib_file).unwrap();

        // Modules resolved as imports
        let mod_foo = lib_node
            .imports
            .iter()
            .find(|i| i.raw_specifier == "mod foo")
            .expect("mod foo import");
        assert_eq!(mod_foo.resolved_file_id.as_deref(), Some("src/foo.rs"));

        let mod_bar = lib_node
            .imports
            .iter()
            .find(|i| i.raw_specifier == "mod bar")
            .expect("mod bar import");
        assert_eq!(mod_bar.resolved_file_id.as_deref(), Some("src/bar/mod.rs"));

        // Flattened `use crate::foo::{helper, Widget as W};`
        let helper_imp = lib_node
            .imports
            .iter()
            .find(|i| i.raw_specifier == "crate::foo::helper")
            .expect("helper import");
        assert_eq!(helper_imp.resolved_file_id.as_deref(), Some("src/foo.rs"));
        assert_eq!(helper_imp.external_package, None);

        // External crate import
        let serde_imp = lib_node
            .imports
            .iter()
            .find(|i| i.raw_specifier == "serde::Serialize")
            .expect("serde import");
        assert_eq!(serde_imp.resolved_file_id, None);
        assert_eq!(serde_imp.external_package.as_deref(), Some("serde"));

        // Exports: Named, ReExport, Wildcard
        assert!(lib_node.exports.iter().any(|e| e.name == "foo" && e.kind == ExportKind::Named));
        assert!(lib_node.exports.iter().any(|e| e.name == "VERSION" && e.kind == ExportKind::Named));
        assert!(lib_node.exports.iter().any(|e| e.name == "App" && e.kind == ExportKind::Named));
        assert!(lib_node.exports.iter().any(|e| {
            e.name == "run_bar"
                && e.kind == ExportKind::ReExport
                && e.reexport_source.as_deref() == Some("src/bar/mod.rs")
        }));
        assert!(lib_node.exports.iter().any(|e| {
            e.name == "*"
                && e.kind == ExportKind::Wildcard
                && e.reexport_source.as_deref() == Some("src/foo.rs")
        }));

        // Symbols and visibilities
        let start_sym = lib_node
            .symbols
            .iter()
            .find(|s| s.name == "start" && s.kind == SymbolKind::Method)
            .expect("App::start method");
        assert_eq!(start_sym.visibility, Visibility::Public);
        assert!(start_sym.span.start_line >= 1);
        assert!(start_sym.span.end_line >= start_sym.span.start_line);

        // Reference linking from `App::start` -> `helper()` in `src/foo.rs` and `self.finish(v)`
        assert!(start_sym.references.iter().any(|r| {
            r.target_name == "helper"
                && r.is_call
                && r.target_file_id.as_deref() == Some("src/foo.rs")
        }));
        assert!(start_sym.references.iter().any(|r| {
            r.target_name == "finish" && r.is_call
        }));

        let finish_sym = lib_node
            .symbols
            .iter()
            .find(|s| s.name == "finish" && s.kind == SymbolKind::Method)
            .expect("App::finish method");
        assert_eq!(finish_sym.visibility, Visibility::Crate);
        assert!(finish_sym.references.iter().any(|r| {
            r.target_name == "run_bar"
                && r.is_call
                && r.target_file_id.as_deref() == Some("src/bar/mod.rs")
        }));

        // Check `super::foo::helper` resolution in `src/bar/mod.rs`
        let bar_node = analyzer.analyze_file(&proj.root, &bar_file).unwrap();
        let super_imp = bar_node
            .imports
            .iter()
            .find(|i| i.raw_specifier == "super::foo::helper")
            .expect("super import");
        assert_eq!(super_imp.resolved_file_id.as_deref(), Some("src/foo.rs"));

        let run_bar_sym = bar_node
            .symbols
            .iter()
            .find(|s| s.name == "run_bar")
            .expect("run_bar fn");
        assert!(run_bar_sym.references.iter().any(|r| {
            r.target_name == "helper"
                && r.is_call
                && r.target_file_id.as_deref() == Some("src/foo.rs")
        }));

        // Check `src/foo.rs` symbols
        let foo_node = analyzer.analyze_file(&proj.root, &foo_file).unwrap();
        assert!(foo_node.symbols.iter().any(|s| s.name == "Widget" && s.kind == SymbolKind::Struct));
        assert!(foo_node.symbols.iter().any(|s| s.name == "helper" && s.kind == SymbolKind::Function));
    }

    #[test]
    fn resolves_workspace_member_crate_imports() {
        let proj = TempProject::new("workspace");
        proj.write(
            "Cargo.toml",
            r#"[workspace]
members = ["crates/*"]
"#,
        );
        proj.write(
            "crates/alpha/Cargo.toml",
            r#"[package]
name = "alpha-core"
version = "0.1.0"
edition = "2021"
"#,
        );
        proj.write(
            "crates/alpha/src/lib.rs",
            "pub mod utils;\n",
        );
        proj.write(
            "crates/alpha/src/utils.rs",
            "pub fn greet() {}\n",
        );
        proj.write(
            "crates/beta/Cargo.toml",
            r#"[package]
name = "beta-app"
version = "0.1.0"
edition = "2021"
"#,
        );
        let beta_lib = proj.write(
            "crates/beta/src/lib.rs",
            r#"use alpha_core::utils::greet;

pub fn main_entry() {
    greet();
}
"#,
        );

        let analyzer = RustAnalyzer::new();
        let node = analyzer.analyze_file(&proj.root, &beta_lib).unwrap();
        let imp = node
            .imports
            .iter()
            .find(|i| i.raw_specifier == "alpha_core::utils::greet")
            .expect("workspace member import");
        assert_eq!(
            imp.resolved_file_id.as_deref(),
            Some("crates/alpha/src/utils.rs")
        );
        assert_eq!(imp.external_package, None);

        let entry = node
            .symbols
            .iter()
            .find(|s| s.name == "main_entry")
            .expect("main_entry fn");
        assert!(entry.references.iter().any(|r| {
            r.target_name == "greet"
                && r.is_call
                && r.target_file_id.as_deref() == Some("crates/alpha/src/utils.rs")
        }));
    }
}
