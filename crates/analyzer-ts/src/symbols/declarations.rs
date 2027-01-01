//! Symbol extraction for functions, classes, variables, interfaces, types, and enums.

use csg_core::{SymbolKind, SymbolNode, Visibility};
use oxc_ast::ast::{
    BindingPatternKind, Class, ClassElement, Declaration, Expression, Function, PropertyKey,
    VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::Visit;

use super::{FileExtractor, ReferenceCollector};

impl<'a> FileExtractor<'a> {
    pub(super) fn extract_declaration(&mut self, decl: &Declaration<'_>, is_exported: bool) {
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

    pub(super) fn extract_function(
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

    pub(super) fn extract_class(
        &mut self,
        c: &Class<'_>,
        is_exported: bool,
        fallback_name: Option<&str>,
    ) {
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
}
