//! Business rule / test scenario extraction from TypeScript and JavaScript test suites.

use std::collections::{BTreeSet, HashMap, HashSet};

use csg_core::{BusinessRule, ImportRecord};
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_ast_visit::Visit;

use crate::imports::ImportedBinding;
use crate::symbols::ReferenceCollector;
use crate::LineIndex;

pub(crate) fn is_ts_test_file(rel_path: &str, imports: &[ImportRecord]) -> bool {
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

pub(crate) fn detect_ts_test_framework(imports: &[ImportRecord]) -> &'static str {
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

pub(crate) struct TestRuleCollector<'a> {
    pub(crate) file_id: &'a str,
    pub(crate) line_index: &'a LineIndex,
    pub(crate) imported_bindings: &'a HashMap<String, ImportedBinding>,
    pub(crate) local_symbol_names: &'a HashSet<String>,
    pub(crate) framework: &'static str,
    pub(crate) suite_stack: Vec<String>,
    pub(crate) rules: Vec<BusinessRule>,
}

impl<'a> Visit<'a> for TestRuleCollector<'a> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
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
