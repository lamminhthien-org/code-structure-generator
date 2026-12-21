use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use csg_core::{BusinessRule, ProjectMap};

use crate::util::module_group_for_path;

/// Render human- and AI-readable `BUSINESS_RULES.md` extracted from test suites.
pub fn render_business_rules_docs(map: &ProjectMap) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Business Rules & Test Scenarios\n");
    let _ = writeln!(
        out,
        "> Automatically extracted from test suites (`describe`/`it`/`test` in TS/JS and `#[test]` in Rust) to document expected business logic and verified behaviors.\n"
    );

    // Summary metrics
    let mut by_module: BTreeMap<String, Vec<&BusinessRule>> = BTreeMap::new();
    let mut test_files: BTreeMap<&str, usize> = BTreeMap::new();
    let mut frameworks: BTreeMap<&str, usize> = BTreeMap::new();

    for rule in &map.business_rules {
        let module = module_group_for_path(&rule.file_id);
        by_module.entry(module).or_default().push(rule);
        *test_files.entry(rule.file_id.as_str()).or_insert(0) += 1;
        *frameworks.entry(rule.framework.as_str()).or_insert(0) += 1;
    }

    let fw_summary = if frameworks.is_empty() {
        "None".to_string()
    } else {
        frameworks
            .iter()
            .map(|(fw, count)| format!("`{fw}` ({count})"))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let _ = writeln!(out, "## Summary\n");
    let _ = writeln!(out, "| Metric | Value |");
    let _ = writeln!(out, "| :--- | :--- |");
    let _ = writeln!(out, "| Root Path | `{}` |", map.root_path);
    let _ = writeln!(out, "| Scanned At | `{}` |", map.scanned_at);
    let _ = writeln!(out, "| Total Business Rules | {} |", map.business_rules.len());
    let _ = writeln!(out, "| Test Files Analyzed | {} |", test_files.len());
    let _ = writeln!(out, "| Modules Covered | {} |", by_module.len());
    let _ = writeln!(out, "| Frameworks | {} |", fw_summary);
    let _ = writeln!(out);

    if map.business_rules.is_empty() {
        let _ = writeln!(
            out,
            "_No test cases or business rules were detected in this repository._\n"
        );
        return out;
    }

    // Group by module -> file -> suite
    for (module_name, module_rules) in &by_module {
        let _ = writeln!(
            out,
            "## Module: `{}` ({} rules)\n",
            module_name,
            module_rules.len()
        );

        let mut by_file: BTreeMap<&str, Vec<&BusinessRule>> = BTreeMap::new();
        for rule in module_rules {
            by_file.entry(rule.file_id.as_str()).or_default().push(rule);
        }

        for (file_id, file_rules) in by_file {
            let _ = writeln!(out, "### `{}`\n", file_id);

            let mut by_suite: BTreeMap<String, Vec<&BusinessRule>> = BTreeMap::new();
            for rule in file_rules {
                let suite_key = if rule.suite.is_empty() {
                    String::new()
                } else {
                    rule.suite.join(" > ")
                };
                by_suite.entry(suite_key).or_default().push(rule);
            }

            for (suite_label, suite_rules) in by_suite {
                if !suite_label.is_empty() {
                    let _ = writeln!(out, "#### {}\n", suite_label);
                }

                for rule in suite_rules {
                    let exercised = if rule.exercised_symbols.is_empty() {
                        String::new()
                    } else {
                        let syms = rule
                            .exercised_symbols
                            .iter()
                            .take(8)
                            .map(|s| format!("`{s}`"))
                            .collect::<Vec<_>>()
                            .join(", ");
                        let extra = if rule.exercised_symbols.len() > 8 {
                            format!(" (+{} more)", rule.exercised_symbols.len() - 8)
                        } else {
                            String::new()
                        };
                        format!(" — exercises: {syms}{extra}")
                    };

                    let _ = writeln!(
                        out,
                        "- **{}** (`L{}-L{}`, `{}`){}",
                        rule.name,
                        rule.span.start_line,
                        rule.span.end_line,
                        rule.framework,
                        exercised
                    );
                }
                let _ = writeln!(out);
            }
        }
    }

    out
}

/// Write `render_business_rules_docs` output to `out_path`.
pub fn export_business_rules_docs(map: &ProjectMap, out_path: &Path) -> Result<(), String> {
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create parent directory: {e}"))?;
        }
    }

    let content = render_business_rules_docs(map);
    fs::write(out_path, content)
        .map_err(|e| format!("Failed to write business rules docs to {:?}: {e}", out_path))
}
