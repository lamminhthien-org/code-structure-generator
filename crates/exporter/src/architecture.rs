use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use csg_core::{FileNode, ProjectMap};

use crate::util::{
    compute_symbol_reference_summary, escape_mermaid_label, format_language, format_symbol_kind,
    group_files_by_module, module_group_for_path, sanitize_mermaid_id, SymbolReferenceSummary,
};

const MAX_FILE_LEVEL_MERMAID_NODES: usize = 40;
const MAX_SYMBOL_MERMAID_EDGES: usize = 30;

/// Render human-readable `ARCHITECTURE.md` with metrics, warnings, Mermaid diagram, and module table.
pub fn render_architecture_docs(map: &ProjectMap) -> String {
    let grouped = group_files_by_module(map);
    let sym_summary = compute_symbol_reference_summary(map);
    render_architecture_docs_with_precomputed(map, &grouped, &sym_summary)
}

pub(crate) fn render_architecture_docs_with_precomputed(
    map: &ProjectMap,
    grouped: &BTreeMap<String, Vec<&FileNode>>,
    sym_summary: &SymbolReferenceSummary,
) -> String {
    let estimated_cap = 2048
        + grouped.len() * 160
        + map.files.len().min(MAX_FILE_LEVEL_MERMAID_NODES) * 96
        + map.external_deps.len() * 32;
    let mut out = String::with_capacity(estimated_cap);
    let _ = writeln!(out, "# Architecture Overview\n");

    // Overview & Metrics
    let languages = if map.languages.is_empty() {
        "None".to_string()
    } else {
        map.languages
            .iter()
            .map(|l| format_language(*l))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let _ = writeln!(out, "## Metrics\n");
    let _ = writeln!(out, "| Metric | Value |");
    let _ = writeln!(out, "| :--- | :--- |");
    let _ = writeln!(out, "| Root Path | `{}` |", map.root_path);
    let _ = writeln!(out, "| Scanned At | `{}` |", map.scanned_at);
    let _ = writeln!(out, "| Languages | {} |", languages);
    let _ = writeln!(out, "| Files | {} |", map.metrics.total_files);
    let _ = writeln!(out, "| Symbols | {} |", map.metrics.total_symbols);
    let _ = writeln!(out, "| Business Rules (Tests) | {} |", map.metrics.total_business_rules);
    let _ = writeln!(out, "| Dependency Edges | {} |", map.metrics.total_edges);
    let _ = writeln!(out, "| Symbol Reference Edges | {} |", map.symbol_edges.len());
    let _ = writeln!(out, "| Entry Points | {} |", map.metrics.entry_points.len());
    let _ = writeln!(out, "| Orphan Files | {} |", map.metrics.orphan_files.len());
    let _ = writeln!(out, "| Circular Dependencies | {} |", map.metrics.cycles.len());
    let _ = writeln!(out);

    // Entry Points
    let _ = writeln!(out, "## Entry Points\n");
    if map.metrics.entry_points.is_empty() {
        let _ = writeln!(out, "_No entry points detected._\n");
    } else {
        for ep in &map.metrics.entry_points {
            let _ = writeln!(out, "- `{}`", ep);
        }
        let _ = writeln!(out);
    }

    // Circular Dependency Warnings
    let _ = writeln!(out, "## Circular Dependency Warnings\n");
    if map.metrics.cycles.is_empty() {
        let _ = writeln!(out, "None detected.\n");
    } else {
        for (idx, cycle) in map.metrics.cycles.iter().enumerate() {
            let chain = cycle
                .iter()
                .map(|f| format!("`{}`", f))
                .collect::<Vec<_>>()
                .join(" <-> ");
            let _ = writeln!(out, "{}. {}", idx + 1, chain);
        }
        let _ = writeln!(out);
    }

    // External Dependencies
    let _ = writeln!(out, "## External Dependencies\n");
    if map.external_deps.is_empty() {
        let _ = writeln!(out, "_None detected._\n");
    } else {
        for dep in &map.external_deps {
            let _ = writeln!(out, "- `{}`", dep);
        }
        let _ = writeln!(out);
    }

    // Mermaid Dependency Diagram (File / Module level)
    let _ = writeln!(out, "## Dependency Diagram\n");
    if map.files.len() > MAX_FILE_LEVEL_MERMAID_NODES {
        let _ = writeln!(
            out,
            "_Repository has {} files (> {}); showing module-level dependency graph for readability._\n",
            map.files.len(),
            MAX_FILE_LEVEL_MERMAID_NODES
        );
        render_module_level_mermaid(&mut out, map, grouped);
    } else {
        render_file_level_mermaid(&mut out, map);
    }

    // Symbol Reference Hubs & Diagram (Functions, Constants, Variables, Types)
    let _ = writeln!(out, "## Symbol Reference Hubs\n");
    if sym_summary.hubs.is_empty() {
        let _ = writeln!(out, "_No symbol-level references detected._\n");
    } else {
        let _ = writeln!(
            out,
            "| Symbol | Kind | File | Referenced By (In) | Uses (Out) |"
        );
        let _ = writeln!(out, "| :--- | :--- | :--- | ---: | ---: |");
        for hub in sym_summary.hubs.iter().take(20) {
            let _ = writeln!(
                out,
                "| `{}` | `{}` | `{}:{}` | {} | {} |",
                hub.name,
                format_symbol_kind(hub.kind),
                hub.file_id,
                hub.start_line,
                hub.in_refs,
                hub.out_refs
            );
        }
        let _ = writeln!(out);
    }

    if !sym_summary.edges.is_empty() {
        let _ = writeln!(out, "## Symbol Reference Diagram\n");
        if sym_summary.edges.len() > MAX_SYMBOL_MERMAID_EDGES {
            let _ = writeln!(
                out,
                "_Showing top {} of {} symbol reference edges._\n",
                MAX_SYMBOL_MERMAID_EDGES,
                sym_summary.edges.len()
            );
        }
        let _ = writeln!(out, "```mermaid");
        let _ = writeln!(out, "flowchart LR");
        let mut declared: BTreeSet<String> = BTreeSet::new();
        for edge in sym_summary.edges.iter().take(MAX_SYMBOL_MERMAID_EDGES) {
            let from_id = sanitize_mermaid_id(&edge.from_id);
            let to_id = sanitize_mermaid_id(&edge.to_id);
            if declared.insert(from_id.clone()) {
                let _ = writeln!(
                    out,
                    "    {}[\"{}\"]",
                    from_id,
                    escape_mermaid_label(&edge.from_label)
                );
            }
            if declared.insert(to_id.clone()) {
                let _ = writeln!(
                    out,
                    "    {}[\"{}\"]",
                    to_id,
                    escape_mermaid_label(&edge.to_label)
                );
            }
            let arrow = if edge.has_call { "-->" } else { "-.->" };
            let label = if edge.has_call { "call" } else { "ref" };
            let _ = writeln!(out, "    {} {}|{}| {}", from_id, arrow, label, to_id);
        }
        let _ = writeln!(out, "```\n");
    }

    // Module-by-Module Reference Table
    let _ = writeln!(out, "## Module Reference\n");
    if grouped.is_empty() {
        let _ = writeln!(out, "_No modules found._\n");
    } else {
        // Compute outbound module dependencies per module.
        let mut mod_deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for edge in &map.file_edges {
            let from_mod = module_group_for_path(&edge.from_file_id);
            let to_mod = module_group_for_path(&edge.to_file_id);
            if from_mod != to_mod {
                mod_deps.entry(from_mod).or_default().insert(to_mod);
            }
        }

        let _ = writeln!(
            out,
            "| Module | Files | Lines | Symbols | Exports | Outbound Module Deps |"
        );
        let _ = writeln!(out, "| :--- | ---: | ---: | ---: | ---: | :--- |");
        for (module_name, files) in grouped {
            let total_lines: usize = files.iter().map(|f| f.line_count).sum();
            let total_symbols: usize = files.iter().map(|f| f.symbols.len()).sum();
            let total_exports: usize = files.iter().map(|f| f.exports.len()).sum();
            let deps_str = mod_deps
                .get(module_name)
                .map(|set| {
                    set.iter()
                        .map(|d| format!("`{}`", d))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "—".to_string());

            let _ = writeln!(
                out,
                "| `{}` | {} | {} | {} | {} | {} |",
                module_name,
                files.len(),
                total_lines,
                total_symbols,
                total_exports,
                deps_str
            );
        }
        let _ = writeln!(out);
    }

    out
}

/// Write `render_architecture_docs` output to `out_path`.
pub fn export_architecture_docs(map: &ProjectMap, out_path: &Path) -> Result<(), String> {
    let grouped = group_files_by_module(map);
    let sym_summary = compute_symbol_reference_summary(map);
    export_architecture_docs_with_precomputed(map, out_path, &grouped, &sym_summary)
}

pub(crate) fn export_architecture_docs_with_precomputed(
    map: &ProjectMap,
    out_path: &Path,
    grouped: &BTreeMap<String, Vec<&FileNode>>,
    sym_summary: &SymbolReferenceSummary,
) -> Result<(), String> {
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create parent directory: {e}"))?;
        }
    }

    let content = render_architecture_docs_with_precomputed(map, grouped, sym_summary);
    fs::write(out_path, content)
        .map_err(|e| format!("Failed to write architecture docs to {:?}: {e}", out_path))
}

fn render_file_level_mermaid(out: &mut String, map: &ProjectMap) {
    let _ = writeln!(out, "```mermaid");
    let _ = writeln!(out, "flowchart LR");

    for file in &map.files {
        let id = sanitize_mermaid_id(&file.id);
        let label = escape_mermaid_label(&file.rel_path);
        let _ = writeln!(out, "    {}[\"{}\"]", id, label);
    }

    let mut edges: BTreeSet<(String, String)> = BTreeSet::new();
    for edge in &map.file_edges {
        if edge.from_file_id != edge.to_file_id {
            edges.insert((
                sanitize_mermaid_id(&edge.from_file_id),
                sanitize_mermaid_id(&edge.to_file_id),
            ));
        }
    }

    for (from_id, to_id) in edges {
        let _ = writeln!(out, "    {} --> {}", from_id, to_id);
    }

    let _ = writeln!(out, "```\n");
}

fn render_module_level_mermaid(
    out: &mut String,
    map: &ProjectMap,
    grouped: &BTreeMap<String, Vec<&csg_core::FileNode>>,
) {
    let _ = writeln!(out, "```mermaid");
    let _ = writeln!(out, "flowchart LR");

    for (module_name, files) in grouped {
        let id = sanitize_mermaid_id(module_name);
        let label = escape_mermaid_label(&format!("{} ({} files)", module_name, files.len()));
        let _ = writeln!(out, "    {}[\"{}\"]", id, label);
    }

    let mut edges: BTreeSet<(String, String)> = BTreeSet::new();
    for edge in &map.file_edges {
        let from_mod = module_group_for_path(&edge.from_file_id);
        let to_mod = module_group_for_path(&edge.to_file_id);
        if from_mod != to_mod {
            edges.insert((sanitize_mermaid_id(&from_mod), sanitize_mermaid_id(&to_mod)));
        }
    }

    for (from_id, to_id) in edges {
        let _ = writeln!(out, "    {} --> {}", from_id, to_id);
    }

    let _ = writeln!(out, "```\n");
}
