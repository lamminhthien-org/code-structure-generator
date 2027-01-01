//! Static import and export collection for TypeScript/JavaScript ASTs.

use csg_core::{ExportKind, ExportRecord, ImportRecord};
use oxc_ast::ast::{
    ExportAllDeclaration, ExportDefaultDeclaration, ExportDefaultDeclarationKind,
    ExportNamedDeclaration, ImportDeclaration, ImportDeclarationSpecifier,
};

use crate::imports::{declaration_names, module_export_name_str, ImportedBinding};

use super::FileExtractor;

impl<'a> FileExtractor<'a> {
    pub(super) fn collect_import_declaration(&mut self, decl: &ImportDeclaration<'_>) {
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

    pub(super) fn collect_export_named_declaration(&mut self, decl: &ExportNamedDeclaration<'_>) {
        let line = self.line_index.line_of(decl.span.start);
        if let Some(source) = &decl.source {
            let specifier = source.value.as_str();
            let (resolved_file_id, external_package) = self.resolve_specifier(specifier);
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

    pub(super) fn collect_export_default_declaration(
        &mut self,
        decl: &ExportDefaultDeclaration<'_>,
    ) {
        let line = self.line_index.line_of(decl.span.start);
        let local_name = match &decl.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                f.id.as_ref().map(|id| id.name.as_str().to_string())
            }
            ExportDefaultDeclarationKind::ClassDeclaration(c) => {
                c.id.as_ref().map(|id| id.name.as_str().to_string())
            }
            ExportDefaultDeclarationKind::Identifier(id) => Some(id.name.as_str().to_string()),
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

    pub(super) fn collect_export_all_declaration(&mut self, decl: &ExportAllDeclaration<'_>) {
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
}
