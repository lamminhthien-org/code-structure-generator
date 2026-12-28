mod render;
mod signature;
mod source;
mod types;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use csg_core::{BusinessRule, FileNode, ProjectMap, ReferenceEdge, SymbolNode};
use serde::{Deserialize, Serialize};

use crate::util::format_symbol_kind;

use self::render::{
    build_function_details, code_fence_lang, collect_languages, render_function_detail,
    render_mermaid_flow,
};
use self::source::{extract_span_snippet, full_path_for, SourceCache};
use self::types::{
    collect_type_identifiers, detect_config_constants, detect_env_vars, is_data_structure_kind,
};

const MAX_RELATED_SYMBOLS: usize = 15;
const MAX_DATA_STRUCTURES: usize = 25;
const MAX_TYPE_SNIPPET_LINES: usize = 60;
const MAX_CONST_SNIPPET_LINES: usize = 20;
const MAX_CONST_ITEMS: usize = 20;
const MAX_SIGNATURE_LINES: usize = 10;
const MAX_MERMAID_EDGES: usize = 30;

fn default_max_hops() -> usize {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolAiDocOptions {
    #[serde(default)]
    pub include_related_symbols: bool,
    #[serde(default = "default_max_hops")]
    pub max_hops: usize,
}

impl Default for SymbolAiDocOptions {
    fn default() -> Self {
        Self {
            include_related_symbols: false,
            max_hops: default_max_hops(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct SymbolRefEntry<'a> {
    pub(super) file: &'a FileNode,
    pub(super) symbol: &'a SymbolNode,
}

pub(super) struct ParsedParam {
    pub(super) name: String,
    pub(super) param_type: String,
    pub(super) optional_or_default: String,
}

pub(super) struct FunctionDetails<'a> {
    pub(super) entry: SymbolRefEntry<'a>,
    pub(super) doc_comment: Option<String>,
    pub(super) full_signature: String,
    pub(super) params: Vec<ParsedParam>,
    pub(super) return_type: Option<String>,
    pub(super) callers: Vec<&'a ReferenceEdge>,
    pub(super) callees: Vec<&'a ReferenceEdge>,
    pub(super) business_rules: Vec<&'a BusinessRule>,
}

pub(super) struct EnvVarHit {
    pub(super) key: String,
    pub(super) file_rel_path: String,
    pub(super) line: usize,
    pub(super) source_scope: &'static str,
}

struct HashSetOrdered<'a> {
    seen: BTreeSet<&'a str>,
}

impl<'a> HashSetOrdered<'a> {
    fn new() -> Self {
        Self {
            seen: BTreeSet::new(),
        }
    }

    fn insert(&mut self, value: &'a str) -> bool {
        self.seen.insert(value)
    }
}

/// Render a rich, AI-ready Markdown context document for one or more selected symbols.
pub fn render_symbol_ai_doc(
    map: &ProjectMap,
    symbol_ids: &[String],
    options: Option<SymbolAiDocOptions>,
) -> Result<String, String> {
    if symbol_ids.is_empty() {
        return Err("At least one symbol must be selected".to_string());
    }

    let opts = options.unwrap_or_default();
    let max_hops = opts.max_hops.clamp(1, 2);

    // Build lookup indexes
    let mut by_id: HashMap<&str, SymbolRefEntry<'_>> = HashMap::new();
    let mut by_name: HashMap<&str, Vec<SymbolRefEntry<'_>>> = HashMap::new();
    let mut files_by_id: HashMap<&str, &FileNode> = HashMap::new();
    let mut type_symbols_by_name: HashMap<&str, Vec<SymbolRefEntry<'_>>> = HashMap::new();

    for file in &map.files {
        files_by_id.insert(file.id.as_str(), file);
        for sym in &file.symbols {
            let entry = SymbolRefEntry { file, symbol: sym };
            by_id.insert(sym.id.as_str(), entry);
            by_name.entry(sym.name.as_str()).or_default().push(entry);
            if is_data_structure_kind(sym.kind) {
                type_symbols_by_name
                    .entry(sym.name.as_str())
                    .or_default()
                    .push(entry);
            }
        }
    }

    // Resolve primary targets preserving order and deduplicating
    let mut primary_targets: Vec<SymbolRefEntry<'_>> = Vec::new();
    let mut primary_id_set: HashSetOrdered = HashSetOrdered::new();

    for raw in symbol_ids {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let found = by_id
            .get(trimmed)
            .copied()
            .or_else(|| by_name.get(trimmed).and_then(|v| v.first().copied()));
        if let Some(entry) = found {
            if primary_id_set.insert(entry.symbol.id.as_str()) {
                primary_targets.push(entry);
            }
        }
    }

    if primary_targets.is_empty() {
        return Err(format!(
            "None of the requested symbols were found in project map: {}",
            symbol_ids.join(", ")
        ));
    }

    // Optionally expand connected symbols via map.symbol_edges
    let mut related_targets: Vec<SymbolRefEntry<'_>> = Vec::new();
    let mut related_id_set: BTreeSet<&str> = BTreeSet::new();

    if opts.include_related_symbols {
        let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
        for edge in &map.symbol_edges {
            if by_id.contains_key(edge.from_symbol_id.as_str())
                && by_id.contains_key(edge.to_symbol_id.as_str())
            {
                adj.entry(edge.from_symbol_id.as_str())
                    .or_default()
                    .push(edge.to_symbol_id.as_str());
                adj.entry(edge.to_symbol_id.as_str())
                    .or_default()
                    .push(edge.from_symbol_id.as_str());
            }
        }

        let mut visited: BTreeSet<&str> = BTreeSet::new();
        let mut queue: VecDeque<(&str, usize)> = VecDeque::new();
        for t in &primary_targets {
            visited.insert(t.symbol.id.as_str());
            queue.push_back((t.symbol.id.as_str(), 0));
        }

        'bfs: while let Some((curr_id, depth)) = queue.pop_front() {
            if depth >= max_hops {
                continue;
            }
            if let Some(neighbors) = adj.get(curr_id) {
                for &next_id in neighbors {
                    if !visited.insert(next_id) {
                        continue;
                    }
                    if let Some(&entry) = by_id.get(next_id) {
                        related_targets.push(entry);
                        related_id_set.insert(next_id);
                        if related_targets.len() >= MAX_RELATED_SYMBOLS {
                            break 'bfs;
                        }
                        queue.push_back((next_id, depth + 1));
                    }
                }
            }
        }
    }

    let mut cache = SourceCache::new(&map.root_path);

    // Build function details for primary and related targets
    let primary_details: Vec<FunctionDetails<'_>> = primary_targets
        .iter()
        .map(|&entry| build_function_details(map, entry, &mut cache))
        .collect();

    let related_details: Vec<FunctionDetails<'_>> = related_targets
        .iter()
        .map(|&entry| build_function_details(map, entry, &mut cache))
        .collect();

    // Collect custom type identifiers from documented functions
    let mut type_candidates: BTreeSet<String> = BTreeSet::new();
    for detail in primary_details.iter().chain(related_details.iter()) {
        for p in &detail.params {
            collect_type_identifiers(&p.param_type, &mut type_candidates);
        }
        if let Some(ret) = &detail.return_type {
            collect_type_identifiers(ret, &mut type_candidates);
        }
    }

    // Match project types + 1 level of nested resolution
    let mut data_structures: Vec<SymbolRefEntry<'_>> = Vec::new();
    let mut seen_type_ids: BTreeSet<&str> = BTreeSet::new();

    for name in &type_candidates {
        if let Some(entries) = type_symbols_by_name.get(name.as_str()) {
            for &entry in entries {
                if data_structures.len() >= MAX_DATA_STRUCTURES {
                    break;
                }
                if seen_type_ids.insert(entry.symbol.id.as_str()) {
                    data_structures.push(entry);
                }
            }
        }
    }

    // 1 level nested type resolution
    let initial_len = data_structures.len();
    let mut nested_candidates: BTreeSet<String> = BTreeSet::new();
    for entry in &data_structures[..initial_len] {
        let snippet = extract_span_snippet(
            entry.file,
            entry.symbol.span.start_line,
            entry.symbol.span.end_line,
            MAX_TYPE_SNIPPET_LINES,
            &mut cache,
        )
        .unwrap_or_else(|| entry.symbol.signature.clone());
        collect_type_identifiers(&snippet, &mut nested_candidates);
    }

    for name in &nested_candidates {
        if data_structures.len() >= MAX_DATA_STRUCTURES {
            break;
        }
        if let Some(entries) = type_symbols_by_name.get(name.as_str()) {
            for &entry in entries {
                if data_structures.len() >= MAX_DATA_STRUCTURES {
                    break;
                }
                if seen_type_ids.insert(entry.symbol.id.as_str()) {
                    data_structures.push(entry);
                }
            }
        }
    }

    // Collect environment variables & config/constant symbols
    let env_vars = detect_env_vars(&primary_targets, &mut cache);
    let config_consts = detect_config_constants(map, &primary_targets, &by_id, &files_by_id);

    // Build Relevant File Paths map (preserving roles per file)
    let mut file_roles: BTreeMap<&str, (&FileNode, BTreeSet<&'static str>)> = BTreeMap::new();
    fn add_role<'a>(
        roles_map: &mut BTreeMap<&'a str, (&'a FileNode, BTreeSet<&'static str>)>,
        file: &'a FileNode,
        role: &'static str,
    ) {
        roles_map
            .entry(file.id.as_str())
            .or_insert_with(|| (file, BTreeSet::new()))
            .1
            .insert(role);
    }

    for t in &primary_targets {
        add_role(&mut file_roles, t.file, "Target Function");
    }
    for t in &related_targets {
        add_role(&mut file_roles, t.file, "Related Symbol");
    }
    for d in &primary_details {
        for c in &d.callers {
            if let Some(&f) = files_by_id.get(c.from_file_id.as_str()) {
                add_role(&mut file_roles, f, "Caller / Callee");
            }
        }
        for c in &d.callees {
            if let Some(&f) = files_by_id.get(c.to_file_id.as_str()) {
                add_role(&mut file_roles, f, "Caller / Callee");
            }
        }
    }
    for ds in &data_structures {
        add_role(&mut file_roles, ds.file, "Data Structure");
    }
    for cc in &config_consts {
        add_role(&mut file_roles, cc.file, "Config / Constant");
    }

    // --- Render Markdown ---
    let mut out = String::new();

    if primary_targets.len() == 1 {
        let _ = writeln!(
            out,
            "# AI Function Context Document: `{}`\n",
            primary_targets[0].symbol.name
        );
    } else {
        let _ = writeln!(out, "# AI Function Context Document\n");
    }

    let languages = collect_languages(&primary_targets, &related_targets);
    let _ = writeln!(out, "- **Root:** `{}`", map.root_path);
    let _ = writeln!(
        out,
        "- **Targets:** {} primary{}{}",
        primary_targets.len(),
        if !related_targets.is_empty() {
            format!(", {} related (max {} hops)", related_targets.len(), max_hops)
        } else {
            String::new()
        },
        if !languages.is_empty() {
            format!(" | **Languages:** {}", languages.join(", "))
        } else {
            String::new()
        }
    );
    let _ = writeln!(out);

    // Section 1: Relevant File Paths
    let _ = writeln!(out, "## 1. Relevant File Paths\n");
    let _ = writeln!(out, "| Role | Relative Path | Full Path | Lines |");
    let _ = writeln!(out, "| --- | --- | --- | ---: |");
    for (file, roles) in file_roles.values() {
        let role_str = roles.iter().copied().collect::<Vec<_>>().join(", ");
        let full = full_path_for(file, &map.root_path);
        let _ = writeln!(
            out,
            "| {} | `{}` | `{}` | {} |",
            role_str, file.rel_path, full, file.line_count
        );
    }
    let _ = writeln!(out);

    // Section 2: Call & Reference Flow (Mermaid)
    let _ = writeln!(out, "## 2. Call & Reference Flow\n");
    render_mermaid_flow(&mut out, map, &primary_targets, &related_id_set, &by_id);

    // Section 3: Function Specifications
    let _ = writeln!(out, "## 3. Function Specifications (Input / Output & Behavior)\n");
    if primary_details.len() > 1 || !related_details.is_empty() {
        let _ = writeln!(out, "### Primary Target Functions\n");
    }
    for detail in &primary_details {
        render_function_detail(&mut out, detail, false);
    }

    if !related_details.is_empty() {
        let _ = writeln!(out, "### Related Connected Symbols\n");
        for detail in &related_details {
            render_function_detail(&mut out, detail, true);
        }
    }

    // Section 4: Input & Output Data Structures
    let _ = writeln!(out, "## 4. Input & Output Data Structures\n");
    if data_structures.is_empty() {
        let _ = writeln!(
            out,
            "_No project-defined custom data structures matched the documented signatures._\n"
        );
    } else {
        for entry in &data_structures {
            let lang_tag = code_fence_lang(entry.file.language);
            let _ = writeln!(
                out,
                "### `{}` (`{}` in `{}:L{}-L{}`)\n",
                entry.symbol.name,
                format_symbol_kind(entry.symbol.kind),
                entry.file.rel_path,
                entry.symbol.span.start_line,
                entry.symbol.span.end_line
            );
            let snippet = extract_span_snippet(
                entry.file,
                entry.symbol.span.start_line,
                entry.symbol.span.end_line,
                MAX_TYPE_SNIPPET_LINES,
                &mut cache,
            )
            .unwrap_or_else(|| entry.symbol.signature.clone());
            let _ = writeln!(out, "```{lang_tag}\n{snippet}\n```\n");
        }
    }

    // Section 5: Related Configurations & Constants
    let _ = writeln!(out, "## 5. Related Configurations & Constants\n");
    if env_vars.is_empty() && config_consts.is_empty() {
        let _ = writeln!(
            out,
            "_No explicit environment variables or config constants detected._\n"
        );
    } else {
        if !env_vars.is_empty() {
            let _ = writeln!(out, "### Environment Variables\n");
            let _ = writeln!(out, "| Variable | Location | Scope |");
            let _ = writeln!(out, "| --- | --- | --- |");
            for ev in &env_vars {
                let _ = writeln!(
                    out,
                    "| `{}` | `{}:L{}` | {} |",
                    ev.key, ev.file_rel_path, ev.line, ev.source_scope
                );
            }
            let _ = writeln!(out);
        }

        if !config_consts.is_empty() {
            let _ = writeln!(out, "### Config & Constant Symbols\n");
            for entry in &config_consts {
                let lang_tag = code_fence_lang(entry.file.language);
                let _ = writeln!(
                    out,
                    "#### `{}` (`{}` in `{}:L{}-L{}`)\n",
                    entry.symbol.name,
                    format_symbol_kind(entry.symbol.kind),
                    entry.file.rel_path,
                    entry.symbol.span.start_line,
                    entry.symbol.span.end_line
                );
                let snippet = extract_span_snippet(
                    entry.file,
                    entry.symbol.span.start_line,
                    entry.symbol.span.end_line,
                    MAX_CONST_SNIPPET_LINES,
                    &mut cache,
                )
                .unwrap_or_else(|| entry.symbol.signature.clone());
                let _ = writeln!(out, "```{lang_tag}\n{snippet}\n```\n");
            }
        }
    }

    Ok(out)
}

/// Export the rendered AI Function Context Document to `out_path`.
pub fn export_symbol_ai_doc(
    map: &ProjectMap,
    symbol_ids: &[String],
    options: Option<SymbolAiDocOptions>,
    out_path: &Path,
) -> Result<(), String> {
    let markdown = render_symbol_ai_doc(map, symbol_ids, options)?;
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create parent directory: {e}"))?;
        }
    }
    fs::write(out_path, markdown)
        .map_err(|e| format!("Failed to write AI document to {}: {e}", out_path.display()))
}
