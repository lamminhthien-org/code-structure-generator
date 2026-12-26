//! TypeScript and JavaScript static analyzer powered by Oxc.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use csg_core::{
    normalize_rel_path, BusinessRule, DiscoveredFile, ExportKind, ExportRecord, FileNode,
    ImportRecord, Language, LanguageAnalyzer, Span, SymbolKind, SymbolNode, SymbolRef, Visibility,
};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, BindingPatternKind, Class, ClassElement, Declaration, ExportDefaultDeclarationKind,
    Expression, Function, ImportDeclarationSpecifier, ModuleExportName, Program, PropertyKey,
    Statement, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::Visit;
use oxc_parser::Parser;
use oxc_resolver::{
    ResolveOptions, Resolver, TsconfigDiscovery, TsconfigOptions, TsconfigReferences,
};
use oxc_span::SourceType;

/// TypeScript / JavaScript analyzer implementing [`csg_core::LanguageAnalyzer`].
#[derive(Debug, Default)]
pub struct TsAnalyzer {
    resolver_cache: Mutex<HashMap<PathBuf, Arc<(PathBuf, Resolver)>>>,
}

impl TsAnalyzer {
    pub fn new() -> Self {
        Self::default()
    }

    fn get_or_init_resolver(&self, root: &Path) -> Arc<(PathBuf, Resolver)> {
        let mut cache = self
            .resolver_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(entry) = cache.get(root) {
            return Arc::clone(entry);
        }
        let canonical_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let resolver = build_resolver(&canonical_root);
        let entry = Arc::new((canonical_root, resolver));
        cache.insert(root.to_path_buf(), Arc::clone(&entry));
        entry
    }
}

impl LanguageAnalyzer for TsAnalyzer {
    fn supports(&self, lang: Language) -> bool {
        matches!(
            lang,
            Language::TypeScript | Language::Tsx | Language::JavaScript | Language::Jsx
        )
    }

    fn analyze_file(&self, root: &Path, file: &DiscoveredFile) -> Result<FileNode, String> {
        let source = fs::read_to_string(&file.abs_path).map_err(|e| {
            format!(
                "Failed to read file '{}': {e}",
                file.abs_path.display()
            )
        })?;

        let line_count = source.lines().count();
        let line_index = LineIndex::new(&source);

        let source_type = match file.language {
            Language::TypeScript => SourceType::ts(),
            Language::Tsx => SourceType::tsx(),
            Language::JavaScript => SourceType::mjs(),
            Language::Jsx => SourceType::jsx(),
            other => {
                return Err(format!(
                    "Unsupported language {other:?} for TsAnalyzer on '{}'",
                    file.rel_path
                ));
            }
        };

        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, &source, source_type).parse();
        if parsed.panicked {
            return Err(format!(
                "Oxc parser panicked while parsing '{}'",
                file.rel_path
            ));
        }

        let cached = self.get_or_init_resolver(root);
        let (canonical_root, resolver) = cached.as_ref();
        let file_dir = file
            .abs_path
            .parent()
            .unwrap_or_else(|| Path::new("."));

        let mut extractor = FileExtractor {
            file_id: &file.id,
            source: &source,
            line_index: &line_index,
            resolver,
            root,
            canonical_root: canonical_root.as_path(),
            file_dir,
            imports: Vec::new(),
            exports: Vec::new(),
            symbols: Vec::new(),
            business_rules: Vec::new(),
            imported_bindings: HashMap::new(),
            exported_local_names: HashSet::new(),
            local_symbol_names: HashSet::new(),
        };

        extractor.extract_program(&parsed.program);

        Ok(FileNode {
            id: file.id.clone(),
            rel_path: file.rel_path.clone(),
            abs_path: file.abs_path.to_string_lossy().into_owned(),
            language: file.language,
            size_bytes: file.size_bytes,
            line_count,
            imports: extractor.imports,
            exports: extractor.exports,
            symbols: extractor.symbols,
            business_rules: extractor.business_rules,
        })
    }
}

fn build_resolver(canonical_root: &Path) -> Resolver {
    let tsconfig_path = canonical_root.join("tsconfig.json");
    let tsconfig = if tsconfig_path.is_file() {
        Some(TsconfigDiscovery::Manual(TsconfigOptions {
            config_file: tsconfig_path,
            references: TsconfigReferences::Auto,
        }))
    } else {
        None
    };

    let options = ResolveOptions {
        extensions: vec![
            ".ts".into(),
            ".tsx".into(),
            ".mts".into(),
            ".cts".into(),
            ".js".into(),
            ".jsx".into(),
            ".mjs".into(),
            ".cjs".into(),
            ".json".into(),
        ],
        condition_names: vec![
            "import".into(),
            "require".into(),
            "node".into(),
            "default".into(),
        ],
        tsconfig,
        ..ResolveOptions::default()
    };

    Resolver::new(options)
}

/// Precomputed line start byte offsets for fast 1-indexed line lookup.
struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    fn new(source: &str) -> Self {
        let mut starts = vec![0usize];
        for (idx, b) in source.bytes().enumerate() {
            if b == b'\n' {
                starts.push(idx + 1);
            }
        }
        Self { starts }
    }

    fn line_of(&self, byte_offset: u32) -> usize {
        let offset = byte_offset as usize;
        match self.starts.binary_search(&offset) {
            Ok(idx) => idx + 1,
            Err(idx) => idx.max(1),
        }
    }

    fn span_of(&self, span: oxc_span::Span) -> Span {
        let start_line = self.line_of(span.start);
        let end_offset = if span.end > span.start {
            span.end - 1
        } else {
            span.end
        };
        let end_line = self.line_of(end_offset).max(start_line);
        Span {
            start_line,
            end_line,
        }
    }
}

#[derive(Debug, Clone)]
struct ImportedBinding {
    target_file_id: Option<String>,
    /// Original exported name in the target module, or `"*"` for namespace imports.
    original_name: String,
    is_namespace: bool,
}

struct FileExtractor<'a> {
    file_id: &'a str,
    source: &'a str,
    line_index: &'a LineIndex,
    resolver: &'a Resolver,
    root: &'a Path,
    canonical_root: &'a Path,
    file_dir: &'a Path,
    imports: Vec<ImportRecord>,
    exports: Vec<ExportRecord>,
    symbols: Vec<SymbolNode>,
    business_rules: Vec<BusinessRule>,
    imported_bindings: HashMap<String, ImportedBinding>,
    exported_local_names: HashSet<String>,
    local_symbol_names: HashSet<String>,
}

impl<'a> FileExtractor<'a> {
    fn resolve_specifier(&self, specifier: &str) -> (Option<String>, Option<String>) {
        if let Ok(resolution) = self.resolver.resolve(self.file_dir, specifier) {
            let resolved_path = resolution.path();
            let in_node_modules = resolved_path
                .components()
                .any(|c| c.as_os_str() == "node_modules");

            if !in_node_modules {
                if let Ok(rel) = resolved_path.strip_prefix(self.canonical_root) {
                    return (Some(normalize_rel_path(rel)), None);
                }
                if let Ok(rel) = resolved_path.strip_prefix(self.root) {
                    return (Some(normalize_rel_path(rel)), None);
                }
                if let Ok(canon) = resolved_path.canonicalize() {
                    if let Ok(rel) = canon.strip_prefix(self.canonical_root) {
                        return (Some(normalize_rel_path(rel)), None);
                    }
                }
            }

            if !specifier.starts_with('.') && !specifier.starts_with('/') {
                return (None, Some(extract_package_name(specifier)));
            }
            return (None, None);
        }

        if specifier.starts_with('.') || specifier.starts_with('/') {
            (None, None)
        } else {
            (None, Some(extract_package_name(specifier)))
        }
    }

    fn extract_program(&mut self, program: &Program<'_>) {
        // Pass 1: Collect static imports, exports, and local symbol names.
        for stmt in &program.body {
            match stmt {
                Statement::ImportDeclaration(decl) => {
                    let specifier = decl.source.value.as_str();
                    let (resolved_file_id, external_package) = self.resolve_specifier(specifier);
                    let line = self.line_index.line_of(decl.span.start);
                    let is_type_only = decl.import_kind.is_type();
                    let mut imported_names = Vec::new();

                    if let Some(specifiers) = &decl.specifiers {
                        for spec in specifiers {
                            match spec {
                                ImportDeclarationSpecifier::ImportSpecifier(s) => {
                                    let imported = module_export_name_str(&s.imported);
                                    let local = s.local.name.as_str().to_string();
                                    imported_names.push(imported.clone());
                                    self.imported_bindings.insert(
                                        local,
                                        ImportedBinding {
                                            target_file_id: resolved_file_id.clone(),
                                            original_name: imported,
                                            is_namespace: false,
                                        },
                                    );
                                }
                                ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                                    let local = s.local.name.as_str().to_string();
                                    imported_names.push("default".to_string());
                                    self.imported_bindings.insert(
                                        local,
                                        ImportedBinding {
                                            target_file_id: resolved_file_id.clone(),
                                            original_name: "default".to_string(),
                                            is_namespace: false,
                                        },
                                    );
                                }
                                ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                                    let local = s.local.name.as_str().to_string();
                                    imported_names.push("*".to_string());
                                    self.imported_bindings.insert(
                                        local,
                                        ImportedBinding {
                                            target_file_id: resolved_file_id.clone(),
                                            original_name: "*".to_string(),
                                            is_namespace: true,
                                        },
                                    );
                                }
                            }
                        }
                    }

                    self.imports.push(ImportRecord {
                        raw_specifier: specifier.to_string(),
                        resolved_file_id,
                        external_package,
                        imported_names,
                        is_type_only,
                        is_dynamic: false,
                        line,
                    });
                }
                Statement::ExportNamedDeclaration(decl) => {
                    let line = self.line_index.line_of(decl.span.start);
                    if let Some(source) = &decl.source {
                        let specifier = source.value.as_str();
                        let (resolved_file_id, external_package) =
                            self.resolve_specifier(specifier);
                        let reexport_source = resolved_file_id
                            .clone()
                            .or_else(|| Some(specifier.to_string()));
                        let mut imported_names = Vec::new();

                        for spec in &decl.specifiers {
                            let local = module_export_name_str(&spec.local);
                            let exported = module_export_name_str(&spec.exported);
                            imported_names.push(local.clone());
                            self.exports.push(ExportRecord {
                                name: exported,
                                local_name: Some(local),
                                kind: ExportKind::ReExport,
                                reexport_source: reexport_source.clone(),
                                line,
                            });
                        }

                        self.imports.push(ImportRecord {
                            raw_specifier: specifier.to_string(),
                            resolved_file_id,
                            external_package,
                            imported_names,
                            is_type_only: decl.export_kind.is_type(),
                            is_dynamic: false,
                            line,
                        });
                    } else {
                        for spec in &decl.specifiers {
                            let local = module_export_name_str(&spec.local);
                            let exported = module_export_name_str(&spec.exported);
                            self.exported_local_names.insert(local.clone());
                            self.exports.push(ExportRecord {
                                name: exported,
                                local_name: Some(local),
                                kind: ExportKind::Named,
                                reexport_source: None,
                                line,
                            });
                        }

                        if let Some(inner_decl) = &decl.declaration {
                            for name in declaration_names(inner_decl) {
                                self.exported_local_names.insert(name.clone());
                                self.exports.push(ExportRecord {
                                    name: name.clone(),
                                    local_name: Some(name),
                                    kind: ExportKind::Named,
                                    reexport_source: None,
                                    line,
                                });
                            }
                        }
                    }
                }
                Statement::ExportDefaultDeclaration(decl) => {
                    let line = self.line_index.line_of(decl.span.start);
                    let local_name = match &decl.declaration {
                        ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                            f.id.as_ref().map(|id| id.name.as_str().to_string())
                        }
                        ExportDefaultDeclarationKind::ClassDeclaration(c) => {
                            c.id.as_ref().map(|id| id.name.as_str().to_string())
                        }
                        ExportDefaultDeclarationKind::Identifier(id) => {
                            Some(id.name.as_str().to_string())
                        }
                        _ => None,
                    };
                    if let Some(local) = &local_name {
                        self.exported_local_names.insert(local.clone());
                    }
                    self.exports.push(ExportRecord {
                        name: "default".to_string(),
                        local_name,
                        kind: ExportKind::Default,
                        reexport_source: None,
                        line,
                    });
                }
                Statement::ExportAllDeclaration(decl) => {
                    let line = self.line_index.line_of(decl.span.start);
                    let specifier = decl.source.value.as_str();
                    let (resolved_file_id, external_package) = self.resolve_specifier(specifier);
                    let reexport_source = resolved_file_id
                        .clone()
                        .or_else(|| Some(specifier.to_string()));
                    let exported_name = decl
                        .exported
                        .as_ref()
                        .map(module_export_name_str)
                        .unwrap_or_else(|| "*".to_string());

                    self.exports.push(ExportRecord {
                        name: exported_name,
                        local_name: None,
                        kind: ExportKind::Wildcard,
                        reexport_source,
                        line,
                    });

                    self.imports.push(ImportRecord {
                        raw_specifier: specifier.to_string(),
                        resolved_file_id,
                        external_package,
                        imported_names: vec!["*".to_string()],
                        is_type_only: decl.export_kind.is_type(),
                        is_dynamic: false,
                        line,
                    });
                }
                Statement::VariableDeclaration(var_decl) => {
                    self.collect_require_bindings(var_decl);
                }
                _ => {}
            }
        }

        // Collect dynamic `import('...')` and `require('...')` calls across the whole program.
        let mut dyn_collector = DynamicImportCollector {
            imports: Vec::new(),
        };
        dyn_collector.visit_program(program);
        for (specifier, is_dynamic, offset) in dyn_collector.imports {
            let (resolved_file_id, external_package) = self.resolve_specifier(&specifier);
            let line = self.line_index.line_of(offset);
            self.imports.push(ImportRecord {
                raw_specifier: specifier,
                resolved_file_id,
                external_package,
                imported_names: Vec::new(),
                is_type_only: false,
                is_dynamic,
                line,
            });
        }

        // Pre-collect local top-level symbol names for intra-file reference resolution.
        for stmt in &program.body {
            match stmt {
                Statement::ExportNamedDeclaration(decl) => {
                    if let Some(d) = &decl.declaration {
                        for name in declaration_names(d) {
                            self.local_symbol_names.insert(name);
                        }
                    }
                }
                Statement::ExportDefaultDeclaration(decl) => match &decl.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                        if let Some(id) = &f.id {
                            self.local_symbol_names.insert(id.name.as_str().to_string());
                        }
                    }
                    ExportDefaultDeclarationKind::ClassDeclaration(c) => {
                        if let Some(id) = &c.id {
                            self.local_symbol_names.insert(id.name.as_str().to_string());
                        }
                    }
                    _ => {}
                },
                stmt => {
                    if let Some(d) = stmt.as_declaration() {
                        for name in declaration_names(d) {
                            self.local_symbol_names.insert(name);
                        }
                    }
                }
            }
        }

        // Pass 2: Extract symbols and their references.
        for stmt in &program.body {
            match stmt {
                Statement::ExportNamedDeclaration(decl) => {
                    if let Some(inner) = &decl.declaration {
                        self.extract_declaration(inner, true);
                    }
                }
                Statement::ExportDefaultDeclaration(decl) => match &decl.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                        self.extract_function(f, true, Some("default"));
                    }
                    ExportDefaultDeclarationKind::ClassDeclaration(c) => {
                        self.extract_class(c, true, Some("default"));
                    }
                    _ => {}
                },
                stmt => {
                    if let Some(inner) = stmt.as_declaration() {
                        self.extract_declaration(inner, false);
                    }
                }
            }
        }

        // Pass 3: Extract business rules / test scenarios from test blocks.
        if is_ts_test_file(self.file_id, &self.imports) {
            let framework = detect_ts_test_framework(&self.imports);
            let mut rule_collector = TestRuleCollector {
                file_id: self.file_id,
                line_index: self.line_index,
                imported_bindings: &self.imported_bindings,
                local_symbol_names: &self.local_symbol_names,
                framework,
                suite_stack: Vec::new(),
                rules: Vec::new(),
            };
            rule_collector.visit_program(program);
            self.business_rules = rule_collector.rules;
        }
    }

    fn collect_require_bindings(&mut self, var_decl: &VariableDeclaration<'_>) {
        for declarator in &var_decl.declarations {
            let Some(init) = &declarator.init else {
                continue;
            };
            let Some(specifier) = extract_require_specifier(init) else {
                continue;
            };
            let (resolved_file_id, _) = self.resolve_specifier(&specifier);
            match &declarator.id.kind {
                BindingPatternKind::BindingIdentifier(id) => {
                    self.imported_bindings.insert(
                        id.name.as_str().to_string(),
                        ImportedBinding {
                            target_file_id: resolved_file_id,
                            original_name: "default".to_string(),
                            is_namespace: true,
                        },
                    );
                }
                BindingPatternKind::ObjectPattern(obj) => {
                    for prop in &obj.properties {
                        if let PropertyKey::StaticIdentifier(key) = &prop.key {
                            let orig = key.name.as_str().to_string();
                            let local = match &prop.value.kind {
                                BindingPatternKind::BindingIdentifier(id) => {
                                    id.name.as_str().to_string()
                                }
                                _ => orig.clone(),
                            };
                            self.imported_bindings.insert(
                                local,
                                ImportedBinding {
                                    target_file_id: resolved_file_id.clone(),
                                    original_name: orig,
                                    is_namespace: false,
                                },
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn visibility_for(&self, name: &str, force_public: bool) -> Visibility {
        if force_public || self.exported_local_names.contains(name) {
            Visibility::Public
        } else {
            Visibility::Private
        }
    }

    fn extract_declaration(&mut self, decl: &Declaration<'_>, is_exported: bool) {
        match decl {
            Declaration::FunctionDeclaration(f) => self.extract_function(f, is_exported, None),
            Declaration::ClassDeclaration(c) => self.extract_class(c, is_exported, None),
            Declaration::VariableDeclaration(v) => self.extract_variable_decl(v, is_exported),
            Declaration::TSInterfaceDeclaration(i) => {
                let name = i.id.name.as_str().to_string();
                let visibility = self.visibility_for(&name, is_exported);
                let span = self.line_index.span_of(i.span);
                self.symbols.push(SymbolNode {
                    id: format!("{}:{name}", self.file_id),
                    signature: format!("interface {name}"),
                    name,
                    kind: SymbolKind::Interface,
                    visibility,
                    span,
                    references: Vec::new(),
                });
            }
            Declaration::TSTypeAliasDeclaration(t) => {
                let name = t.id.name.as_str().to_string();
                let visibility = self.visibility_for(&name, is_exported);
                let span = self.line_index.span_of(t.span);
                self.symbols.push(SymbolNode {
                    id: format!("{}:{name}", self.file_id),
                    signature: format!("type {name}"),
                    name,
                    kind: SymbolKind::TypeAlias,
                    visibility,
                    span,
                    references: Vec::new(),
                });
            }
            Declaration::TSEnumDeclaration(e) => {
                let name = e.id.name.as_str().to_string();
                let visibility = self.visibility_for(&name, is_exported);
                let span = self.line_index.span_of(e.span);
                self.symbols.push(SymbolNode {
                    id: format!("{}:{name}", self.file_id),
                    signature: format!("enum {name}"),
                    name,
                    kind: SymbolKind::Enum,
                    visibility,
                    span,
                    references: Vec::new(),
                });
            }
            _ => {}
        }
    }

    fn extract_function(
        &mut self,
        f: &Function<'_>,
        is_exported: bool,
        fallback_name: Option<&str>,
    ) {
        let Some(name) = f
            .id
            .as_ref()
            .map(|id| id.name.as_str().to_string())
            .or_else(|| fallback_name.map(ToString::to_string))
        else {
            return;
        };

        let visibility = self.visibility_for(&name, is_exported);
        let span = self.line_index.span_of(f.span);
        let async_prefix = if f.r#async { "async " } else { "" };
        let params = self.slice_span(f.params.span);
        let signature = format!("{async_prefix}function {name}{params}");

        let references = if let Some(body) = &f.body {
            let mut collector = ReferenceCollector::new(
                self.file_id,
                self.line_index,
                &self.imported_bindings,
                &self.local_symbol_names,
                &name,
            );
            collector.visit_function_body(body);
            collector.into_refs()
        } else {
            Vec::new()
        };

        self.symbols.push(SymbolNode {
            id: format!("{}:{name}", self.file_id),
            name,
            kind: SymbolKind::Function,
            visibility,
            span,
            signature,
            references,
        });
    }

    fn extract_class(&mut self, c: &Class<'_>, is_exported: bool, fallback_name: Option<&str>) {
        let Some(class_name) = c
            .id
            .as_ref()
            .map(|id| id.name.as_str().to_string())
            .or_else(|| fallback_name.map(ToString::to_string))
        else {
            return;
        };

        let visibility = self.visibility_for(&class_name, is_exported);
        let span = self.line_index.span_of(c.span);

        self.symbols.push(SymbolNode {
            id: format!("{}:{class_name}", self.file_id),
            name: class_name.clone(),
            kind: SymbolKind::Class,
            visibility,
            signature: format!("class {class_name}"),
            span,
            references: Vec::new(),
        });

        for element in &c.body.body {
            if let ClassElement::MethodDefinition(method) = element {
                let method_name = match &method.key {
                    PropertyKey::StaticIdentifier(id) => id.name.as_str().to_string(),
                    PropertyKey::PrivateIdentifier(id) => format!("#{}", id.name.as_str()),
                    _ => continue,
                };
                let full_name = format!("{class_name}.{method_name}");
                let method_span = self.line_index.span_of(method.span);
                let async_prefix = if method.value.r#async { "async " } else { "" };
                let params = self.slice_span(method.value.params.span);
                let signature = format!("{async_prefix}{method_name}{params}");

                let references = if let Some(body) = &method.value.body {
                    let mut collector = ReferenceCollector::new(
                        self.file_id,
                        self.line_index,
                        &self.imported_bindings,
                        &self.local_symbol_names,
                        &full_name,
                    );
                    collector.visit_function_body(body);
                    collector.into_refs()
                } else {
                    Vec::new()
                };

                let method_vis = match method.accessibility {
                    Some(oxc_ast::ast::TSAccessibility::Private)
                    | Some(oxc_ast::ast::TSAccessibility::Protected) => Visibility::Private,
                    _ => visibility,
                };

                self.symbols.push(SymbolNode {
                    id: format!("{}:{full_name}", self.file_id),
                    name: full_name,
                    kind: SymbolKind::Method,
                    visibility: method_vis,
                    signature,
                    span: method_span,
                    references,
                });
            }
        }
    }

    fn extract_variable_decl(&mut self, v: &VariableDeclaration<'_>, is_exported: bool) {
        let kw = match v.kind {
            VariableDeclarationKind::Const => "const",
            VariableDeclarationKind::Let => "let",
            VariableDeclarationKind::Var => "var",
            VariableDeclarationKind::Using => "using",
            VariableDeclarationKind::AwaitUsing => "await using",
        };

        for declarator in &v.declarations {
            let BindingPatternKind::BindingIdentifier(id) = &declarator.id.kind else {
                continue;
            };
            let name = id.name.as_str().to_string();
            let visibility = self.visibility_for(&name, is_exported);
            let span = self.line_index.span_of(declarator.span);

            let (kind, signature, references) = match &declarator.init {
                Some(Expression::ArrowFunctionExpression(arrow)) => {
                    let async_prefix = if arrow.r#async { "async " } else { "" };
                    let params = self.slice_span(arrow.params.span);
                    let sig = format!("{kw} {name} = {async_prefix}{params} => ...");
                    let mut collector = ReferenceCollector::new(
                        self.file_id,
                        self.line_index,
                        &self.imported_bindings,
                        &self.local_symbol_names,
                        &name,
                    );
                    collector.visit_function_body(&arrow.body);
                    (SymbolKind::Function, sig, collector.into_refs())
                }
                Some(Expression::FunctionExpression(func)) => {
                    let async_prefix = if func.r#async { "async " } else { "" };
                    let params = self.slice_span(func.params.span);
                    let sig = format!("{kw} {name} = {async_prefix}function{params}");
                    let refs = if let Some(body) = &func.body {
                        let mut collector = ReferenceCollector::new(
                            self.file_id,
                            self.line_index,
                            &self.imported_bindings,
                            &self.local_symbol_names,
                            &name,
                        );
                        collector.visit_function_body(body);
                        collector.into_refs()
                    } else {
                        Vec::new()
                    };
                    (SymbolKind::Function, sig, refs)
                }
                Some(expr) => {
                    let sym_kind = if v.kind.is_const() {
                        SymbolKind::Const
                    } else {
                        SymbolKind::Variable
                    };
                    let mut collector = ReferenceCollector::new(
                        self.file_id,
                        self.line_index,
                        &self.imported_bindings,
                        &self.local_symbol_names,
                        &name,
                    );
                    collector.visit_expression(expr);
                    (sym_kind, format!("{kw} {name}"), collector.into_refs())
                }
                None => {
                    let sym_kind = if v.kind.is_const() {
                        SymbolKind::Const
                    } else {
                        SymbolKind::Variable
                    };
                    (sym_kind, format!("{kw} {name}"), Vec::new())
                }
            };

            self.symbols.push(SymbolNode {
                id: format!("{}:{name}", self.file_id),
                name,
                kind,
                visibility,
                signature,
                span,
                references,
            });
        }
    }

    fn slice_span(&self, span: oxc_span::Span) -> &str {
        let start = span.start as usize;
        let end = (span.end as usize).min(self.source.len());
        if start <= end && self.source.is_char_boundary(start) && self.source.is_char_boundary(end)
        {
            &self.source[start..end]
        } else {
            "()"
        }
    }
}

struct DynamicImportCollector {
    imports: Vec<(String, bool, u32)>,
}

impl<'a> Visit<'a> for DynamicImportCollector {
    fn visit_import_expression(&mut self, expr: &oxc_ast::ast::ImportExpression<'a>) {
        if let Expression::StringLiteral(lit) = &expr.source {
            self.imports
                .push((lit.value.as_str().to_string(), true, expr.span.start));
        }
        oxc_ast_visit::walk::walk_import_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        if let Some(specifier) = extract_require_from_call(call) {
            self.imports.push((specifier, false, call.span.start));
        }
        oxc_ast_visit::walk::walk_call_expression(self, call);
    }
}

struct ReferenceCollector<'a> {
    file_id: &'a str,
    line_index: &'a LineIndex,
    imported_bindings: &'a HashMap<String, ImportedBinding>,
    local_symbol_names: &'a HashSet<String>,
    owner_name: &'a str,
    refs: Vec<SymbolRef>,
    seen: HashSet<(String, usize, bool)>,
    /// Byte offsets of identifier references already recorded as callees.
    callee_offsets: HashSet<u32>,
}

impl<'a> ReferenceCollector<'a> {
    fn new(
        file_id: &'a str,
        line_index: &'a LineIndex,
        imported_bindings: &'a HashMap<String, ImportedBinding>,
        local_symbol_names: &'a HashSet<String>,
        owner_name: &'a str,
    ) -> Self {
        Self {
            file_id,
            line_index,
            imported_bindings,
            local_symbol_names,
            owner_name,
            refs: Vec::new(),
            seen: HashSet::new(),
            callee_offsets: HashSet::new(),
        }
    }

    fn record(&mut self, name: &str, line: usize, is_call: bool) {
        if name == self.owner_name {
            return;
        }

        if let Some(binding) = self.imported_bindings.get(name) {
            let target_name = if binding.is_namespace {
                name.to_string()
            } else {
                binding.original_name.clone()
            };
            let target_symbol_id = binding
                .target_file_id
                .as_ref()
                .map(|fid| format!("{fid}:{target_name}"));
            if self.seen.insert((target_name.clone(), line, is_call)) {
                self.refs.push(SymbolRef {
                    target_name,
                    target_file_id: binding.target_file_id.clone(),
                    target_symbol_id,
                    line,
                    is_call,
                });
            }
            return;
        }

        if self.local_symbol_names.contains(name) {
            let target_name = name.to_string();
            if self.seen.insert((target_name.clone(), line, is_call)) {
                self.refs.push(SymbolRef {
                    target_symbol_id: Some(format!("{}:{target_name}", self.file_id)),
                    target_file_id: Some(self.file_id.to_string()),
                    target_name,
                    line,
                    is_call,
                });
            }
            return;
        }

        if is_call {
            let target_name = name.to_string();
            if self.seen.insert((target_name.clone(), line, true)) {
                self.refs.push(SymbolRef {
                    target_name,
                    target_file_id: None,
                    target_symbol_id: None,
                    line,
                    is_call: true,
                });
            }
        }
    }

    fn into_refs(self) -> Vec<SymbolRef> {
        self.refs
    }
}

impl<'a> Visit<'a> for ReferenceCollector<'a> {
    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        let line = self.line_index.line_of(call.span.start);
        match &call.callee {
            Expression::Identifier(id) => {
                self.callee_offsets.insert(id.span.start);
                self.record(id.name.as_str(), line, true);
            }
            Expression::StaticMemberExpression(member) => {
                if let Expression::Identifier(obj) = &member.object {
                    if let Some(binding) = self.imported_bindings.get(obj.name.as_str()) {
                        if binding.is_namespace {
                            self.callee_offsets.insert(obj.span.start);
                            let prop_name = member.property.name.as_str().to_string();
                            let target_symbol_id = binding
                                .target_file_id
                                .as_ref()
                                .map(|fid| format!("{fid}:{prop_name}"));
                            if self.seen.insert((prop_name.clone(), line, true)) {
                                self.refs.push(SymbolRef {
                                    target_name: prop_name,
                                    target_file_id: binding.target_file_id.clone(),
                                    target_symbol_id,
                                    line,
                                    is_call: true,
                                });
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        oxc_ast_visit::walk::walk_call_expression(self, call);
    }

    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        if !self.callee_offsets.contains(&id.span.start) {
            let line = self.line_index.line_of(id.span.start);
            self.record(id.name.as_str(), line, false);
        }
    }
}

fn extract_require_specifier(expr: &Expression<'_>) -> Option<String> {
    if let Expression::CallExpression(call) = expr {
        extract_require_from_call(call)
    } else {
        None
    }
}

fn is_ts_test_file(rel_path: &str, imports: &[ImportRecord]) -> bool {
    let lower = rel_path.to_ascii_lowercase();
    if lower.contains(".test.")
        || lower.contains(".spec.")
        || lower.contains("_test.")
        || lower.contains("_spec.")
        || lower.contains("__tests__/")
        || lower.starts_with("tests/")
        || lower.contains("/tests/")
        || lower.starts_with("test/")
        || lower.contains("/test/")
        || lower.starts_with("e2e/")
        || lower.contains("/e2e/")
    {
        return true;
    }
    detect_ts_test_framework(imports) != "js/ts-test"
}

fn detect_ts_test_framework(imports: &[ImportRecord]) -> &'static str {
    for imp in imports {
        let spec = imp.raw_specifier.as_str();
        if spec == "vitest" || spec.starts_with("vitest/") {
            return "vitest";
        }
        if spec == "@jest/globals" || spec == "jest" {
            return "jest";
        }
        if spec == "@playwright/test" {
            return "playwright";
        }
        if spec == "node:test" {
            return "node:test";
        }
        if spec == "mocha" {
            return "mocha";
        }
        if spec == "bun:test" {
            return "bun:test";
        }
    }
    "js/ts-test"
}

fn is_ts_test_noise(name: &str) -> bool {
    matches!(
        name,
        "expect"
            | "describe"
            | "it"
            | "test"
            | "context"
            | "suite"
            | "specify"
            | "vi"
            | "jest"
            | "assert"
            | "beforeEach"
            | "afterEach"
            | "beforeAll"
            | "afterAll"
            | "console"
            | "Promise"
            | "Object"
            | "Array"
            | "Number"
            | "String"
            | "Boolean"
            | "Error"
            | "Date"
            | "Math"
            | "JSON"
            | "setTimeout"
            | "clearTimeout"
    )
}

enum TestCallKind {
    Suite,
    Case,
}

fn classify_test_callee(callee: &Expression<'_>) -> Option<TestCallKind> {
    let root_name = match callee {
        Expression::Identifier(id) => Some(id.name.as_str()),
        Expression::StaticMemberExpression(member) => match &member.object {
            Expression::Identifier(id) => Some(id.name.as_str()),
            Expression::StaticMemberExpression(inner) => match &inner.object {
                Expression::Identifier(id) => Some(id.name.as_str()),
                _ => None,
            },
            _ => None,
        },
        // Handles `describe.each(...)('name', fn)` and `it.each(...)('name', fn)`
        Expression::CallExpression(inner_call) => match &inner_call.callee {
            Expression::StaticMemberExpression(member) => match &member.object {
                Expression::Identifier(id) => Some(id.name.as_str()),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }?;

    match root_name {
        "describe" | "context" | "suite" => Some(TestCallKind::Suite),
        "it" | "test" | "specify" => Some(TestCallKind::Case),
        _ => None,
    }
}

fn extract_string_arg(arg: &Argument<'_>) -> Option<String> {
    match arg {
        Argument::StringLiteral(lit) => {
            let text = lit.value.as_str().trim();
            if text.is_empty() {
                None
            } else {
                Some(text.to_string())
            }
        }
        Argument::TemplateLiteral(tpl) => {
            let joined: String = tpl
                .quasis
                .iter()
                .map(|q| q.value.raw.as_str())
                .collect::<Vec<_>>()
                .join("${...}");
            let text = joined.trim();
            if text.is_empty() {
                None
            } else {
                Some(text.to_string())
            }
        }
        _ => None,
    }
}

struct TestRuleCollector<'a> {
    file_id: &'a str,
    line_index: &'a LineIndex,
    imported_bindings: &'a HashMap<String, ImportedBinding>,
    local_symbol_names: &'a HashSet<String>,
    framework: &'static str,
    suite_stack: Vec<String>,
    rules: Vec<BusinessRule>,
}

impl<'a> Visit<'a> for TestRuleCollector<'a> {
    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        if let Some(kind) = classify_test_callee(&call.callee) {
            if let Some(label) = call.arguments.first().and_then(extract_string_arg) {
                match kind {
                    TestCallKind::Suite => {
                        self.suite_stack.push(label);
                        for arg in call.arguments.iter().skip(1) {
                            self.visit_argument(arg);
                        }
                        self.suite_stack.pop();
                        return;
                    }
                    TestCallKind::Case => {
                        let span = self.line_index.span_of(call.span);
                        let mut exercised: BTreeSet<String> = BTreeSet::new();

                        if let Some(cb_arg) = call.arguments.get(1) {
                            let mut ref_collector = ReferenceCollector::new(
                                self.file_id,
                                self.line_index,
                                self.imported_bindings,
                                self.local_symbol_names,
                                "",
                            );
                            match cb_arg {
                                Argument::ArrowFunctionExpression(arrow) => {
                                    ref_collector.visit_function_body(&arrow.body);
                                }
                                Argument::FunctionExpression(func) => {
                                    if let Some(body) = &func.body {
                                        ref_collector.visit_function_body(body);
                                    }
                                }
                                _ => {}
                            }
                            for r in ref_collector.into_refs() {
                                if !is_ts_test_noise(&r.target_name) {
                                    exercised.insert(r.target_name);
                                }
                            }
                        }

                        let suite_prefix = if self.suite_stack.is_empty() {
                            String::new()
                        } else {
                            format!("{}::", self.suite_stack.join(" > "))
                        };
                        let id = format!(
                            "{}::{suite_prefix}{label}@L{}",
                            self.file_id, span.start_line
                        );

                        self.rules.push(BusinessRule {
                            id,
                            name: label,
                            suite: self.suite_stack.clone(),
                            file_id: self.file_id.to_string(),
                            span,
                            framework: self.framework.to_string(),
                            exercised_symbols: exercised.into_iter().collect(),
                        });
                        return;
                    }
                }
            }
        }

        oxc_ast_visit::walk::walk_call_expression(self, call);
    }
}

fn extract_require_from_call(call: &oxc_ast::ast::CallExpression<'_>) -> Option<String> {
    let Expression::Identifier(id) = &call.callee else {
        return None;
    };
    if id.name.as_str() != "require" {
        return None;
    }
    let first_arg = call.arguments.first()?;
    if let Argument::StringLiteral(lit) = first_arg {
        Some(lit.value.as_str().to_string())
    } else {
        None
    }
}

fn module_export_name_str(name: &ModuleExportName<'_>) -> String {
    match name {
        ModuleExportName::IdentifierName(id) => id.name.as_str().to_string(),
        ModuleExportName::IdentifierReference(id) => id.name.as_str().to_string(),
        ModuleExportName::StringLiteral(lit) => lit.value.as_str().to_string(),
    }
}

fn declaration_names(decl: &Declaration<'_>) -> Vec<String> {
    match decl {
        Declaration::FunctionDeclaration(f) => f
            .id
            .as_ref()
            .map(|id| vec![id.name.as_str().to_string()])
            .unwrap_or_default(),
        Declaration::ClassDeclaration(c) => c
            .id
            .as_ref()
            .map(|id| vec![id.name.as_str().to_string()])
            .unwrap_or_default(),
        Declaration::VariableDeclaration(v) => v
            .declarations
            .iter()
            .filter_map(|d| match &d.id.kind {
                BindingPatternKind::BindingIdentifier(id) => Some(id.name.as_str().to_string()),
                _ => None,
            })
            .collect(),
        Declaration::TSInterfaceDeclaration(i) => vec![i.id.name.as_str().to_string()],
        Declaration::TSTypeAliasDeclaration(t) => vec![t.id.name.as_str().to_string()],
        Declaration::TSEnumDeclaration(e) => vec![e.id.name.as_str().to_string()],
        _ => Vec::new(),
    }
}

fn extract_package_name(specifier: &str) -> String {
    if let Some(rest) = specifier.strip_prefix('@') {
        let mut parts = rest.splitn(3, '/');
        match (parts.next(), parts.next()) {
            (Some(scope), Some(pkg)) => format!("@{scope}/{pkg}"),
            _ => specifier.to_string(),
        }
    } else {
        specifier
            .split('/')
            .next()
            .unwrap_or(specifier)
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use tempfile::TempDir;

    use csg_core::discover_files;

    use super::*;

    fn analyze_dir(root: &Path) -> HashMap<String, FileNode> {
        let analyzer = TsAnalyzer::new();
        let files = discover_files(root).expect("discover files");
        let mut out = HashMap::new();
        for f in files {
            if analyzer.supports(f.language) {
                let node = analyzer
                    .analyze_file(root, &f)
                    .unwrap_or_else(|e| panic!("failed analyzing {}: {e}", f.rel_path));
                out.insert(node.id.clone(), node);
            }
        }
        out
    }

    #[test]
    fn supports_ts_tsx_js_jsx_only() {
        let analyzer = TsAnalyzer::new();
        assert!(analyzer.supports(Language::TypeScript));
        assert!(analyzer.supports(Language::Tsx));
        assert!(analyzer.supports(Language::JavaScript));
        assert!(analyzer.supports(Language::Jsx));
        assert!(!analyzer.supports(Language::Rust));
    }

    #[test]
    fn extracts_imports_exports_symbols_and_references() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("src/math.ts"),
            r#"
export interface Point {
    x: number;
    y: number;
}

export type Scalar = number;

export enum Mode {
    Fast,
    Accurate,
}

export const PI = 3.14;

export function add(a: number, b: number): number {
    return a + b;
}

const secret = 42;

export class Calculator {
    compute(a: number, b: number): number {
        return add(a, b) + secret;
    }
}
"#,
        )
        .unwrap();

        fs::write(
            root.join("src/index.ts"),
            r#"
import { add, PI, Calculator } from './math';
import type { Point } from './math';
import React from 'react';
import { debounce } from 'lodash/debounce';

export { add as sum } from './math';
export * from './math';

export const run = async (x: number) => {
    const calc = new Calculator();
    const lazy = await import('./math');
    return add(x, PI) + calc.compute(x, 1) + Number(Boolean(lazy && React && debounce));
};

export default function main(): Point {
    run(1);
    return { x: 1, y: 2 };
}
"#,
        )
        .unwrap();

        let nodes = analyze_dir(root);
        let math = &nodes["src/math.ts"];
        let index = &nodes["src/index.ts"];

        // Symbols in math.ts
        let sym_by_name: HashMap<&str, &SymbolNode> = math
            .symbols
            .iter()
            .map(|s| (s.name.as_str(), s))
            .collect();

        assert_eq!(sym_by_name["Point"].kind, SymbolKind::Interface);
        assert_eq!(sym_by_name["Point"].visibility, Visibility::Public);
        assert_eq!(sym_by_name["Scalar"].kind, SymbolKind::TypeAlias);
        assert_eq!(sym_by_name["Mode"].kind, SymbolKind::Enum);
        assert_eq!(sym_by_name["PI"].kind, SymbolKind::Const);
        assert_eq!(sym_by_name["add"].kind, SymbolKind::Function);
        assert_eq!(sym_by_name["secret"].visibility, Visibility::Private);
        assert_eq!(sym_by_name["Calculator"].kind, SymbolKind::Class);
        assert_eq!(sym_by_name["Calculator.compute"].kind, SymbolKind::Method);

        // Method references intra-file `add` call and `secret` identifier
        let compute_refs = &sym_by_name["Calculator.compute"].references;
        assert!(compute_refs.iter().any(|r| r.target_name == "add"
            && r.is_call
            && r.target_file_id.as_deref() == Some("src/math.ts")));
        assert!(compute_refs.iter().any(|r| r.target_name == "secret"
            && !r.is_call
            && r.target_file_id.as_deref() == Some("src/math.ts")));

        // Imports in index.ts
        assert!(index.imports.iter().any(|i| i.raw_specifier == "./math"
            && i.resolved_file_id.as_deref() == Some("src/math.ts")
            && !i.is_type_only
            && !i.is_dynamic
            && i.imported_names.contains(&"add".to_string())));
        assert!(index.imports.iter().any(|i| i.raw_specifier == "./math"
            && i.is_type_only
            && i.imported_names.contains(&"Point".to_string())));
        assert!(index.imports.iter().any(|i| i.raw_specifier == "./math"
            && i.is_dynamic
            && i.resolved_file_id.as_deref() == Some("src/math.ts")));
        assert!(index
            .imports
            .iter()
            .any(|i| i.external_package.as_deref() == Some("react")));
        assert!(index
            .imports
            .iter()
            .any(|i| i.external_package.as_deref() == Some("lodash")));

        // Exports in index.ts (re-export, wildcard, named, default)
        assert!(index.exports.iter().any(|e| e.kind == ExportKind::ReExport
            && e.name == "sum"
            && e.local_name.as_deref() == Some("add")
            && e.reexport_source.as_deref() == Some("src/math.ts")));
        assert!(index.exports.iter().any(|e| e.kind == ExportKind::Wildcard
            && e.name == "*"
            && e.reexport_source.as_deref() == Some("src/math.ts")));
        assert!(index
            .exports
            .iter()
            .any(|e| e.kind == ExportKind::Default && e.local_name.as_deref() == Some("main")));

        // Cross-file symbol references in `run`
        let run_sym = index.symbols.iter().find(|s| s.name == "run").unwrap();
        assert_eq!(run_sym.kind, SymbolKind::Function);
        assert!(run_sym.references.iter().any(|r| r.target_name == "add"
            && r.is_call
            && r.target_file_id.as_deref() == Some("src/math.ts")
            && r.target_symbol_id.as_deref() == Some("src/math.ts:add")));
        assert!(run_sym.references.iter().any(|r| r.target_name == "PI"
            && !r.is_call
            && r.target_file_id.as_deref() == Some("src/math.ts")));
    }

    #[test]
    fn resolves_tsconfig_path_aliases_and_cjs_require() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("src/utils")).unwrap();
        fs::write(
            root.join("tsconfig.json"),
            r#"{
  "compilerOptions": {
    "baseUrl": ".",
    "paths": {
      "@utils/*": ["src/utils/*"]
    }
  }
}"#,
        )
        .unwrap();

        fs::write(
            root.join("src/utils/format.ts"),
            "export function formatName(s: string): string { return s.trim(); }\n",
        )
        .unwrap();

        fs::write(
            root.join("src/app.ts"),
            r#"
import { formatName } from '@utils/format';

export function greet(name: string) {
    return formatName(name);
}
"#,
        )
        .unwrap();

        fs::write(
            root.join("src/legacy.js"),
            r#"
const { formatName } = require('./utils/format');

function legacyGreet(n) {
    return formatName(n);
}
"#,
        )
        .unwrap();

        let nodes = analyze_dir(root);

        let app = &nodes["src/app.ts"];
        assert!(app.imports.iter().any(|i| i.raw_specifier == "@utils/format"
            && i.resolved_file_id.as_deref() == Some("src/utils/format.ts")));

        let greet = app.symbols.iter().find(|s| s.name == "greet").unwrap();
        assert!(greet.references.iter().any(|r| r.target_name == "formatName"
            && r.is_call
            && r.target_file_id.as_deref() == Some("src/utils/format.ts")));

        let legacy = &nodes["src/legacy.js"];
        assert!(legacy
            .imports
            .iter()
            .any(|i| i.raw_specifier == "./utils/format"
                && i.resolved_file_id.as_deref() == Some("src/utils/format.ts")
                && !i.is_dynamic));

        let legacy_greet = legacy
            .symbols
            .iter()
            .find(|s| s.name == "legacyGreet")
            .unwrap();
        assert!(legacy_greet
            .references
            .iter()
            .any(|r| r.target_name == "formatName"
                && r.is_call
                && r.target_file_id.as_deref() == Some("src/utils/format.ts")));
    }

    #[test]
    fn handles_tsx_namespace_imports_and_scoped_packages() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("src/helpers.ts"),
            "export function renderLabel(v: string) { return v.toUpperCase(); }\n",
        )
        .unwrap();
        fs::write(
            root.join("src/Button.tsx"),
            r#"
import * as helpers from './helpers';
import { track } from '@analytics/core/browser';

export function Button({ label }: { label: string }) {
    track('render');
    return <button>{helpers.renderLabel(label)}</button>;
}
"#,
        )
        .unwrap();

        let nodes = analyze_dir(root);
        let btn = &nodes["src/Button.tsx"];

        assert_eq!(btn.language, Language::Tsx);
        assert!(btn
            .imports
            .iter()
            .any(|i| i.external_package.as_deref() == Some("@analytics/core")));
        assert!(btn.imports.iter().any(|i| i.raw_specifier == "./helpers"
            && i.resolved_file_id.as_deref() == Some("src/helpers.ts")
            && i.imported_names == vec!["*".to_string()]));

        let btn_sym = btn.symbols.iter().find(|s| s.name == "Button").unwrap();
        assert!(btn_sym.references.iter().any(|r| r.target_name == "renderLabel"
            && r.is_call
            && r.target_file_id.as_deref() == Some("src/helpers.ts")
            && r.target_symbol_id.as_deref() == Some("src/helpers.ts:renderLabel")));
    }

    #[test]
    fn extracts_business_rules_from_ts_test_suites() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();

        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("src/cart.ts"),
            "export function checkout(items: string[]) { return items.length > 0; }\n",
        )
        .unwrap();
        let test_path = root.join("src/cart.test.ts");
        fs::write(
            &test_path,
            r#"import { describe, it, expect } from 'vitest';
import { checkout } from './cart';

describe('CheckoutService', () => {
    describe('when cart is empty', () => {
        it('rejects checkout with empty cart', () => {
            expect(checkout([])).toBe(false);
        });
    });

    test('allows checkout when items exist', () => {
        expect(checkout(['book'])).toBe(true);
    });
});
"#,
        )
        .unwrap();

        let analyzer = TsAnalyzer::new();
        let discovered = DiscoveredFile {
            id: "src/cart.test.ts".to_string(),
            rel_path: "src/cart.test.ts".to_string(),
            abs_path: test_path,
            language: Language::TypeScript,
            size_bytes: 300,
        };
        let node = analyzer.analyze_file(root, &discovered).unwrap();

        assert_eq!(node.business_rules.len(), 2);
        assert_eq!(
            node.business_rules[0].name,
            "rejects checkout with empty cart"
        );
        assert_eq!(
            node.business_rules[0].suite,
            vec!["CheckoutService", "when cart is empty"]
        );
        assert_eq!(node.business_rules[0].framework, "vitest");
        assert!(node.business_rules[0]
            .exercised_symbols
            .contains(&"checkout".to_string()));

        assert_eq!(
            node.business_rules[1].name,
            "allows checkout when items exist"
        );
        assert_eq!(node.business_rules[1].suite, vec!["CheckoutService"]);
    }
}
