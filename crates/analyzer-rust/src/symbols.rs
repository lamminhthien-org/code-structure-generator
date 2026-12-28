use std::collections::{HashMap, HashSet};

use csg_core::{SymbolKind, SymbolNode, SymbolRef};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Expr, ImplItem, Item};

use crate::resolver::CrateResolver;
use crate::util::{compact_tokens, format_signature, map_visibility, to_span, visibility_prefix};

pub(crate) fn collect_symbols(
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

pub(crate) fn extract_references(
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
