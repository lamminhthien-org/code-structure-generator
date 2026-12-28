//! Import, export, and CommonJS `require` extraction helpers.

use oxc_ast::ast::{
    Argument, BindingPatternKind, CallExpression, Declaration, Expression, ImportExpression,
    ModuleExportName,
};
use oxc_ast_visit::Visit;

#[derive(Debug, Clone)]
pub(crate) struct ImportedBinding {
    pub(crate) target_file_id: Option<String>,
    /// Original exported name in the target module, or `"*"` for namespace imports.
    pub(crate) original_name: String,
    pub(crate) is_namespace: bool,
}

pub(crate) struct DynamicImportCollector {
    pub(crate) imports: Vec<(String, bool, u32)>,
}

impl<'a> Visit<'a> for DynamicImportCollector {
    fn visit_import_expression(&mut self, expr: &ImportExpression<'a>) {
        if let Expression::StringLiteral(lit) = &expr.source {
            self.imports
                .push((lit.value.as_str().to_string(), true, expr.span.start));
        }
        oxc_ast_visit::walk::walk_import_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(specifier) = extract_require_from_call(call) {
            self.imports.push((specifier, false, call.span.start));
        }
        oxc_ast_visit::walk::walk_call_expression(self, call);
    }
}

pub(crate) fn extract_require_specifier(expr: &Expression<'_>) -> Option<String> {
    if let Expression::CallExpression(call) = expr {
        extract_require_from_call(call)
    } else {
        None
    }
}

pub(crate) fn extract_require_from_call(call: &CallExpression<'_>) -> Option<String> {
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

pub(crate) fn module_export_name_str(name: &ModuleExportName<'_>) -> String {
    match name {
        ModuleExportName::IdentifierName(id) => id.name.as_str().to_string(),
        ModuleExportName::IdentifierReference(id) => id.name.as_str().to_string(),
        ModuleExportName::StringLiteral(lit) => lit.value.as_str().to_string(),
    }
}

pub(crate) fn declaration_names(decl: &Declaration<'_>) -> Vec<String> {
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
