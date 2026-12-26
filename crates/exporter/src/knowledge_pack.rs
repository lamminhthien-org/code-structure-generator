use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::io::{BufWriter, Write as _};
use std::path::Path;

use csg_core::{FileNode, ProjectMap, ReferenceEdge};
use serde::{Deserialize, Serialize};

use crate::util::{
    compute_symbol_reference_summary, format_export_kind, format_language, format_symbol_kind,
    format_visibility, group_files_by_module, slugify_module, SymbolReferenceSummary,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModuleDocEntry {
    pub module_name: String,
    pub slug: String,
    pub rel_path: String,
    pub file_count: usize,
    pub export_count: usize,
    pub symbol_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgePackManifest {
    pub out_dir: String,
    pub index_path: String,
    pub graph_json_path: String,
    pub module_docs: Vec<ModuleDocEntry>,
    pub total_files: usize,
    pub total_symbols: usize,
}

/// Render `INDEX.md` in memory (suitable for both disk export and UI preview).
pub fn render_knowledge_index(map: &ProjectMap) -> String {
    let grouped = group_files_by_module(map);
    let sym_summary = compute_symbol_reference_summary(map);
    render_knowledge_index_with_precomputed(map, &grouped, &sym_summary)
}

pub(crate) fn render_knowledge_index_with_precomputed(
    map: &ProjectMap,
    grouped: &BTreeMap<String, Vec<&FileNode>>,
    sym_summary: &SymbolReferenceSummary,
) -> String {
    let module_entries = build_module_entries(grouped);

    let estimated_cap = 2048
        + module_entries.len() * 128
        + map.external_deps.len() * 32
        + map.metrics.entry_points.len() * 48;
    let mut out = String::with_capacity(estimated_cap);
    let _ = writeln!(out, "# Codebase Knowledge Index\n");
    let _ = writeln!(
        out,
        "> Progressive-disclosure architecture index generated from static analysis. Read this file first, then open only the relevant `modules/<slug>.md` file(s).\n"
    );

    // Project Stats
    let _ = writeln!(out, "## Project Overview\n");
    let languages = if map.languages.is_empty() {
        "None".to_string()
    } else {
        map.languages
            .iter()
            .map(|l| format_language(*l))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let _ = writeln!(out, "| Metric | Value |");
    let _ = writeln!(out, "| :--- | :--- |");
    let _ = writeln!(out, "| Root Path | `{}` |", map.root_path);
    let _ = writeln!(out, "| Scanned At | `{}` |", map.scanned_at);
    let _ = writeln!(out, "| Languages | {} |", languages);
    let _ = writeln!(out, "| Total Files | {} |", map.metrics.total_files);
    let _ = writeln!(out, "| Total Symbols | {} |", map.metrics.total_symbols);
    let _ = writeln!(out, "| Business Rules (Tests) | {} |", map.metrics.total_business_rules);
    let _ = writeln!(out, "| File Dependency Edges | {} |", map.metrics.total_edges);
    let _ = writeln!(out, "| Cross-File Symbol Refs | {} |", map.symbol_edges.len());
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

    // High-Impact Hub Files
    let _ = writeln!(out, "## High-Impact Hub Files (Edit With Caution)\n");
    let hubs: Vec<_> = map
        .metrics
        .top_hubs
        .iter()
        .filter(|h| h.in_degree > 0)
        .take(15)
        .collect();
    if hubs.is_empty() {
        let _ = writeln!(out, "_No high-impact hub files detected._\n");
    } else {
        let _ = writeln!(out, "| File | Inbound Dependents | Outbound Dependencies |");
        let _ = writeln!(out, "| :--- | ---: | ---: |");
        for hub in hubs {
            let _ = writeln!(
                out,
                "| `{}` | {} | {} |",
                hub.file_id, hub.in_degree, hub.out_degree
            );
        }
        let _ = writeln!(out);
    }

    // High-Impact Hub Symbols (Functions, Constants, Variables, Types)
    let _ = writeln!(
        out,
        "## High-Impact Hub Symbols (Functions, Constants, Variables)\n"
    );
    let sym_hubs: Vec<_> = sym_summary
        .hubs
        .iter()
        .filter(|h| h.in_refs > 0)
        .take(20)
        .collect();
    if sym_hubs.is_empty() {
        let _ = writeln!(out, "_No high-impact hub symbols detected._\n");
    } else {
        let _ = writeln!(
            out,
            "| Symbol | Kind | File | Referenced By (In) | Uses (Out) |"
        );
        let _ = writeln!(out, "| :--- | :--- | :--- | ---: | ---: |");
        for hub in sym_hubs {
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

    // Module Docs Table
    let _ = writeln!(out, "## Module Documentation\n");
    if module_entries.is_empty() {
        let _ = writeln!(out, "_No modules found._\n");
    } else {
        let _ = writeln!(
            out,
            "| Module | Doc Path | Files | Public Exports | Symbols |"
        );
        let _ = writeln!(out, "| :--- | :--- | ---: | ---: | ---: |");
        for entry in &module_entries {
            let _ = writeln!(
                out,
                "| `{}` | [`{}`]({}) | {} | {} | {} |",
                entry.module_name,
                entry.rel_path,
                entry.rel_path,
                entry.file_count,
                entry.export_count,
                entry.symbol_count
            );
        }
        let _ = writeln!(out);
    }

    out
}

/// Export an AI-Agent-ready Knowledge Pack directory (`INDEX.md`, `modules/<slug>.md`, `graph.json`).
pub fn export_knowledge_pack(
    map: &ProjectMap,
    out_dir: &Path,
) -> Result<KnowledgePackManifest, String> {
    let grouped = group_files_by_module(map);
    let sym_summary = compute_symbol_reference_summary(map);
    export_knowledge_pack_with_precomputed(map, out_dir, &grouped, &sym_summary)
}

pub(crate) fn export_knowledge_pack_with_precomputed(
    map: &ProjectMap,
    out_dir: &Path,
    grouped: &BTreeMap<String, Vec<&FileNode>>,
    sym_summary: &SymbolReferenceSummary,
) -> Result<KnowledgePackManifest, String> {
    let modules_dir = out_dir.join("modules");
    fs::create_dir_all(&modules_dir)
        .map_err(|e| format!("Failed to create knowledge pack directory: {e}"))?;

    let module_entries = build_module_entries(grouped);

    // 1. Write INDEX.md
    let index_content = render_knowledge_index_with_precomputed(map, grouped, sym_summary);
    let index_path = out_dir.join("INDEX.md");
    fs::write(&index_path, index_content)
        .map_err(|e| format!("Failed to write INDEX.md: {e}"))?;

    // 2. Write modules/<slug>.md using pre-indexed edges (O(1) lookup per file)
    let edge_index = EdgeIndex::build(map);
    for entry in &module_entries {
        if let Some(files) = grouped.get(&entry.module_name) {
            let doc = render_module_doc(&entry.module_name, files, &edge_index);
            let doc_path = out_dir.join(&entry.rel_path);
            fs::write(&doc_path, doc)
                .map_err(|e| format!("Failed to write {}: {e}", entry.rel_path))?;
        }
    }

    // 3. Write graph.json (streamed via BufWriter to avoid giant in-memory JSON string)
    let graph_json_path = out_dir.join("graph.json");
    let graph_file = fs::File::create(&graph_json_path)
        .map_err(|e| format!("Failed to write graph.json: {e}"))?;
    let mut writer = BufWriter::new(graph_file);
    serde_json::to_writer_pretty(&mut writer, map)
        .map_err(|e| format!("Failed to serialize ProjectMap to JSON: {e}"))?;
    writer
        .flush()
        .map_err(|e| format!("Failed to write graph.json: {e}"))?;

    Ok(KnowledgePackManifest {
        out_dir: out_dir.to_string_lossy().to_string(),
        index_path: index_path.to_string_lossy().to_string(),
        graph_json_path: graph_json_path.to_string_lossy().to_string(),
        module_docs: module_entries,
        total_files: map.metrics.total_files,
        total_symbols: map.metrics.total_symbols,
    })
}

struct EdgeIndex<'a> {
    outbound_files: HashMap<&'a str, BTreeSet<&'a str>>,
    inbound_files: HashMap<&'a str, BTreeSet<&'a str>>,
    outgoing_refs: HashMap<&'a str, Vec<&'a ReferenceEdge>>,
    incoming_refs: HashMap<&'a str, Vec<&'a ReferenceEdge>>,
}

impl<'a> EdgeIndex<'a> {
    fn build(map: &'a ProjectMap) -> Self {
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

fn build_module_entries(grouped: &BTreeMap<String, Vec<&FileNode>>) -> Vec<ModuleDocEntry> {
    let mut entries = Vec::with_capacity(grouped.len());
    let mut used_slugs: BTreeMap<String, usize> = BTreeMap::new();

    for (module_name, files) in grouped {
        let base_slug = slugify_module(module_name);
        let count = used_slugs.entry(base_slug.clone()).or_insert(0);
        *count += 1;
        let slug = if *count == 1 {
            base_slug
        } else {
            format!("{}-{}", base_slug, count)
        };

        let export_count: usize = files.iter().map(|f| f.exports.len()).sum();
        let symbol_count: usize = files.iter().map(|f| f.symbols.len()).sum();

        entries.push(ModuleDocEntry {
            module_name: module_name.clone(),
            rel_path: format!("modules/{}.md", slug),
            slug,
            file_count: files.len(),
            export_count,
            symbol_count,
        });
    }

    entries
}

fn render_module_doc(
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
