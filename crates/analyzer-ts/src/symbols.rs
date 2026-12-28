//! Symbol extraction and reference collection for TypeScript and JavaScript files.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use csg_core::{
    BusinessRule, ExportKind, ExportRecord, ImportRecord, SymbolKind, SymbolNode, SymbolRef,
    Visibility,
};
use oxc_ast::ast::{
    BindingPatternKind, Class, ClassElement, Declaration, ExportDefaultDeclarationKind,
    Expression, Function, ImportDeclarationSpecifier, Program, PropertyKey, Statement,
    VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::Visit;
use oxc_resolver::Resolver;

use crate::business_rules::{detect_ts_test_framework, is_ts_test_file, TestRuleCollector};
use crate::imports::{
    declaration_names, extract_require_specifier, module_export_name_str, DynamicImportCollector,
    ImportedBinding,
};
use crate::resolver::resolve_specifier;
use crate::LineIndex;

pub(crate) struct FileExtractor<'a> {
    pub(crate) file_id: &'a str,
    pub(crate) source: &'a str,
    pub(crate) line_index: &'a LineIndex,
    pub(crate) resolver: &'a Resolver,
    pub(crate) root: &'a Path,
    pub(crate) canonical_root: &'a Path,
    pub(crate) file_dir: &'a Path,
    pub(crate) imports: Vec<ImportRecord>,
    pub(crate) exports: Vec<ExportRecord>,
    pub(crate) symbols: Vec<SymbolNode>,
    pub(crate) business_rules: Vec<BusinessRule>,
    pub(crate) imported_bindings: HashMap<String, ImportedBinding>,
    pub(crate) exported_local_names: HashSet<String>,
    pub(crate) local_symbol_names: HashSet<String>,
}

impl<'a> FileExtractor<'a> {
    fn resolve_specifier(&self, specifier: &str) -> (Option<String>, Option<String>) {
        resolve_specifier(
            self.resolver,
            self.file_dir,
            self.root,
            self.canonical_root,
            specifier,
        )
    }

    pub(crate) fn extract_program(&mut self, program: &Program<'_>) {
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

pub(crate) struct ReferenceCollector<'a> {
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
    pub(crate) fn new(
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

    pub(crate) fn into_refs(self) -> Vec<SymbolRef> {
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
