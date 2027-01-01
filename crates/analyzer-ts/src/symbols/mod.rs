//! Symbol extraction and reference collection for TypeScript and JavaScript files.

mod declarations;
mod imports_exports;
mod references;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use csg_core::{BusinessRule, ExportRecord, ImportRecord, SymbolNode, Visibility};
use oxc_ast::ast::{
    BindingPatternKind, ExportDefaultDeclarationKind, Program, PropertyKey, Statement,
    VariableDeclaration,
};
use oxc_ast_visit::Visit;
use oxc_resolver::Resolver;

use crate::business_rules::{detect_ts_test_framework, is_ts_test_file, TestRuleCollector};
use crate::imports::{
    declaration_names, extract_require_specifier, DynamicImportCollector, ImportedBinding,
};
use crate::resolver::resolve_specifier;
use crate::LineIndex;

pub(crate) use self::references::ReferenceCollector;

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
    pub(super) fn resolve_specifier(&self, specifier: &str) -> (Option<String>, Option<String>) {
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
                Statement::ImportDeclaration(decl) => self.collect_import_declaration(decl),
                Statement::ExportNamedDeclaration(decl) => {
                    self.collect_export_named_declaration(decl);
                }
                Statement::ExportDefaultDeclaration(decl) => {
                    self.collect_export_default_declaration(decl);
                }
                Statement::ExportAllDeclaration(decl) => {
                    self.collect_export_all_declaration(decl);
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

    pub(super) fn visibility_for(&self, name: &str, force_public: bool) -> Visibility {
        if force_public || self.exported_local_names.contains(name) {
            Visibility::Public
        } else {
            Visibility::Private
        }
    }

    pub(super) fn slice_span(&self, span: oxc_span::Span) -> &str {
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
