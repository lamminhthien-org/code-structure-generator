//! Identifier and call reference collection inside TypeScript/JavaScript bodies.

use std::collections::{HashMap, HashSet};

use csg_core::SymbolRef;
use oxc_ast::ast::Expression;
use oxc_ast_visit::Visit;

use crate::imports::ImportedBinding;
use crate::LineIndex;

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
