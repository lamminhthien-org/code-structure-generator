use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;

use csg_core::{FileNode, ProjectMap, ReferenceEdge};

use crate::util::{format_export_kind, format_language, format_symbol_kind, format_visibility};

pub(super) struct EdgeIndex<'a> {
    outbound_files: HashMap<&'a str, BTreeSet<&'a str>>,
    inbound_files: HashMap<&'a str, BTreeSet<&'a str>>,
    outgoing_refs: HashMap<&'a str, Vec<&'a ReferenceEdge>>,
    incoming_refs: HashMap<&'a str, Vec<&'a ReferenceEdge>>,
}

impl<'a> EdgeIndex<'a> {
    pub(super) fn build(map: &'a ProjectMap) -> Self {
        let mut outbound_files: HashMap<&'a str, BTreeSet<&'a str>> = HashMap::new();
        let mut inbound_files: HashMap<&'a str, BTreeSet<&'a str>> = HashMap::new();
        for edge in &map.file_edges {
            outbound_files
                .entry(edge.from_file_id.as_str())
                .or_default()
                .insert(edge.to_file_id.as_str());
            inbound_files
                .entry(edge.to_file_id.as_str())
                .or_default()
                .insert(edge.from_file_id.as_str());
        }

        let mut outgoing_refs: HashMap<&'a str, Vec<&'a ReferenceEdge>> = HashMap::new();
        let mut incoming_refs: HashMap<&'a str, Vec<&'a ReferenceEdge>> = HashMap::new();
        for edge in &map.symbol_edges {
            outgoing_refs
                .entry(edge.from_file_id.as_str())
                .or_default()
                .push(edge);
            incoming_refs
                .entry(edge.to_file_id.as_str())
                .or_default()
                .push(edge);
        }

        for refs in outgoing_refs.values_mut() {
            refs.sort_by(|a, b| {
                a.line
                    .cmp(&b.line)
                    .then_with(|| a.to_file_id.cmp(&b.to_file_id))
                    .then_with(|| a.to_symbol_name.cmp(&b.to_symbol_name))
            });
        }
        for refs in incoming_refs.values_mut() {
            refs.sort_by(|a, b| {
                a.from_file_id
                    .cmp(&b.from_file_id)
                    .then_with(|| a.line.cmp(&b.line))
                    .then_with(|| a.to_symbol_name.cmp(&b.to_symbol_name))
            });
        }

        Self {
            outbound_files,
            inbound_files,
            outgoing_refs,
            incoming_refs,
        }
    }
}

pub(super) fn render_module_doc(
    module_name: &str,
    files: &[&FileNode],
    edge_index: &EdgeIndex<'_>,
) -> String {
    let total_lines: usize = files.iter().map(|f| f.line_count).sum();
    let total_exports: usize = files.iter().map(|f| f.exports.len()).sum();
    let total_symbols: usize = files.iter().map(|f| f.symbols.len()).sum();
    let estimated_cap = 256 + files.len() * 256 + total_exports * 64 + total_symbols * 96;
    let mut out = String::with_capacity(estimated_cap);

    let _ = writeln!(out, "# Module: `{}`\n", module_name);
    let _ = writeln!(
        out,
        "- **Files:** {} | **Lines:** {} | **Exports:** {} | **Symbols:** {}\n",
        files.len(),
        total_lines,
        total_exports,
        total_symbols
    );

    for file in files {
        let _ = writeln!(out, "---\n");
        let _ = writeln!(out, "## `{}`\n", file.rel_path);
        let _ = writeln!(
            out,
            "- **Language:** {} | **Lines:** {}",
            format_language(file.language),
            file.line_count
        );

        // Public exports
        let _ = writeln!(out, "\n### Public Exports\n");
        if file.exports.is_empty() {
            let _ = writeln!(out, "_None_");
        } else {
            for exp in &file.exports {
                let reexport = exp
                    .reexport_source
                    .as_deref()
                    .map(|src| format!(" from `{}`", src))
                    .unwrap_or_default();
                let _ = writeln!(
                    out,
                    "- `{}` ({}, L{}){}",
                    exp.name,
                    format_export_kind(exp.kind),
                    exp.line,
                    reexport
                );
            }
        }

        // Symbol signatures
        let _ = writeln!(out, "\n### Symbols\n");
        if file.symbols.is_empty() {
            let _ = writeln!(out, "_None_");
        } else {
            for sym in &file.symbols {
                let _ = writeln!(
                    out,
                    "- `L{}-L{}` `[{} {}]` `{}`",
                    sym.span.start_line,
                    sym.span.end_line,
                    format_visibility(sym.visibility),
                    format_symbol_kind(sym.kind),
                    sym.signature
                );
            }
        }

        // Outbound file dependencies
        let _ = writeln!(out, "\n### Outbound Dependencies\n");
        match edge_index.outbound_files.get(file.id.as_str()) {
            Some(outbound) if !outbound.is_empty() => {
                for dep in outbound {
                    let _ = writeln!(out, "- `{}`", dep);
                }
            }
            _ => {
                let _ = writeln!(out, "_None_");
            }
        }

        // Inbound dependents
        let _ = writeln!(out, "\n### Inbound Dependents\n");
        match edge_index.inbound_files.get(file.id.as_str()) {
            Some(inbound) if !inbound.is_empty() => {
                for dep in inbound {
                    let _ = writeln!(out, "- `{}`", dep);
                }
            }
            _ => {
                let _ = writeln!(out, "_None_");
            }
        }

        // Key cross-file function calls / references
        let outgoing_refs: &[&ReferenceEdge] = edge_index
            .outgoing_refs
            .get(file.id.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let incoming_refs: &[&ReferenceEdge] = edge_index
            .incoming_refs
            .get(file.id.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        let _ = writeln!(out, "\n### Cross-File Calls & References\n");
        if outgoing_refs.is_empty() && incoming_refs.is_empty() {
            let _ = writeln!(out, "_None_");
        } else {
            for r in outgoing_refs {
                let kind = if r.is_call { "calls" } else { "refs" };
                let _ = writeln!(
                    out,
                    "- `L{}` `{}` {} `{}` in `{}`",
                    r.line, r.from_symbol_id, kind, r.to_symbol_name, r.to_file_id
                );
            }
            for r in incoming_refs {
                let kind = if r.is_call { "called by" } else { "referenced by" };
                let _ = writeln!(
                    out,
                    "- `{}` {} `{}` (`{}` L{})",
                    r.to_symbol_name, kind, r.from_symbol_id, r.from_file_id, r.line
                );
            }
        }

        let _ = writeln!(out);
    }

    out
}
