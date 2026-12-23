use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use csg_core::{BusinessRule, FileNode, Language, ProjectMap, ReferenceEdge, SymbolKind, SymbolNode};
use serde::{Deserialize, Serialize};

use crate::util::{escape_mermaid_label, format_language, format_symbol_kind, format_visibility, sanitize_mermaid_id};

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
struct SymbolRefEntry<'a> {
    file: &'a FileNode,
    symbol: &'a SymbolNode,
}

struct SourceCache<'a> {
    root_path: &'a str,
    files: HashMap<String, Option<Vec<String>>>,
}

impl<'a> SourceCache<'a> {
    fn new(root_path: &'a str) -> Self {
        Self {
            root_path,
            files: HashMap::new(),
        }
    }

    fn get_lines(&mut self, file: &FileNode) -> Option<&[String]> {
        if !self.files.contains_key(&file.id) {
            let loaded = read_file_lines(file, self.root_path);
            self.files.insert(file.id.clone(), loaded);
        }
        self.files.get(&file.id).and_then(|v| v.as_deref())
    }
}

fn read_file_lines(file: &FileNode, root_path: &str) -> Option<Vec<String>> {
    let try_paths = [
        if file.abs_path.is_empty() {
            None
        } else {
            Some(Path::new(&file.abs_path).to_path_buf())
        },
        if root_path.is_empty() {
            None
        } else {
            Some(Path::new(root_path).join(&file.rel_path))
        },
    ];

    for path in try_paths.into_iter().flatten() {
        if let Ok(content) = fs::read_to_string(&path) {
            return Some(content.lines().map(|l| l.to_string()).collect());
        }
    }
    None
}

fn full_path_for(file: &FileNode, root_path: &str) -> String {
    if !file.abs_path.is_empty() {
        file.abs_path.clone()
    } else if !root_path.is_empty() {
        Path::new(root_path)
            .join(&file.rel_path)
            .to_string_lossy()
            .into_owned()
    } else {
        file.rel_path.clone()
    }
}

struct ParsedParam {
    name: String,
    param_type: String,
    optional_or_default: String,
}

struct FunctionDetails<'a> {
    entry: SymbolRefEntry<'a>,
    doc_comment: Option<String>,
    full_signature: String,
    params: Vec<ParsedParam>,
    return_type: Option<String>,
    callers: Vec<&'a ReferenceEdge>,
    callees: Vec<&'a ReferenceEdge>,
    business_rules: Vec<&'a BusinessRule>,
}

struct EnvVarHit {
    key: String,
    file_rel_path: String,
    line: usize,
    source_scope: &'static str,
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
    let config_consts = detect_config_constants(
        map,
        &primary_targets,
        &by_id,
        &files_by_id,
    );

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
    render_mermaid_flow(
        &mut out,
        map,
        &primary_targets,
        &related_id_set,
        &by_id,
    );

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

fn is_data_structure_kind(kind: SymbolKind) -> bool {
    matches!(
        kind,
        SymbolKind::Interface
            | SymbolKind::TypeAlias
            | SymbolKind::Struct
            | SymbolKind::Enum
            | SymbolKind::Class
            | SymbolKind::Trait
    )
}

fn code_fence_lang(lang: Language) -> &'static str {
    match lang {
        Language::TypeScript => "ts",
        Language::Tsx => "tsx",
        Language::JavaScript => "js",
        Language::Jsx => "jsx",
        Language::Rust => "rust",
    }
}

fn collect_languages(
    primary: &[SymbolRefEntry<'_>],
    related: &[SymbolRefEntry<'_>],
) -> Vec<&'static str> {
    let mut langs = BTreeSet::new();
    for entry in primary.iter().chain(related.iter()) {
        langs.insert(entry.file.language);
    }
    langs.into_iter().map(format_language).collect()
}

fn build_function_details<'a>(
    map: &'a ProjectMap,
    entry: SymbolRefEntry<'a>,
    cache: &mut SourceCache<'_>,
) -> FunctionDetails<'a> {
    let lines = cache.get_lines(entry.file);
    let doc_comment = lines.and_then(|ls| extract_doc_comment(ls, entry.symbol.span.start_line));
    let full_signature = lines
        .and_then(|ls| extract_full_signature(ls, entry.symbol.span.start_line, entry.file.language))
        .unwrap_or_else(|| entry.symbol.signature.clone());

    let (params, return_type) = parse_signature_io(&full_signature, entry.file.language);

    let mut callers: Vec<&'a ReferenceEdge> = map
        .symbol_edges
        .iter()
        .filter(|e| {
            e.to_symbol_id == entry.symbol.id
                || (e.to_symbol_id.is_empty()
                    && e.to_file_id == entry.file.id
                    && e.to_symbol_name == entry.symbol.name)
        })
        .collect();
    callers.sort_by(|a, b| {
        a.from_file_id
            .cmp(&b.from_file_id)
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.from_symbol_id.cmp(&b.from_symbol_id))
    });

    let mut callees: Vec<&'a ReferenceEdge> = map
        .symbol_edges
        .iter()
        .filter(|e| e.from_symbol_id == entry.symbol.id)
        .collect();
    callees.sort_by(|a, b| {
        a.line
            .cmp(&b.line)
            .then_with(|| a.to_file_id.cmp(&b.to_file_id))
            .then_with(|| a.to_symbol_name.cmp(&b.to_symbol_name))
    });

    let business_rules: Vec<&'a BusinessRule> = map
        .business_rules
        .iter()
        .filter(|r| r.exercised_symbols.iter().any(|s| s == &entry.symbol.name))
        .collect();

    FunctionDetails {
        entry,
        doc_comment,
        full_signature,
        params,
        return_type,
        callers,
        callees,
        business_rules,
    }
}

fn render_mermaid_flow(
    out: &mut String,
    map: &ProjectMap,
    primary_targets: &[SymbolRefEntry<'_>],
    related_ids: &BTreeSet<&str>,
    by_id: &HashMap<&str, SymbolRefEntry<'_>>,
) {
    let mut focus_ids: BTreeSet<&str> = primary_targets
        .iter()
        .map(|t| t.symbol.id.as_str())
        .collect();
    for &rid in related_ids {
        focus_ids.insert(rid);
    }

    let mut edges_to_render: Vec<(&str, &str, String, String, bool)> = Vec::new();
    let mut seen_edges: BTreeSet<(&str, &str)> = BTreeSet::new();

    for edge in &map.symbol_edges {
        if edges_to_render.len() >= MAX_MERMAID_EDGES {
            break;
        }
        let from_in = focus_ids.contains(edge.from_symbol_id.as_str());
        let to_in = focus_ids.contains(edge.to_symbol_id.as_str());
        if !from_in && !to_in {
            continue;
        }

        let from_key = edge.from_symbol_id.as_str();
        let to_key = if !edge.to_symbol_id.is_empty() {
            edge.to_symbol_id.as_str()
        } else {
            edge.to_symbol_name.as_str()
        };

        if !seen_edges.insert((from_key, to_key)) {
            continue;
        }

        let from_label = by_id
            .get(from_key)
            .map(|e| format!("{} ({})", e.symbol.name, basename(&e.file.rel_path)))
            .unwrap_or_else(|| from_key.to_string());
        let to_label = by_id
            .get(to_key)
            .map(|e| format!("{} ({})", e.symbol.name, basename(&e.file.rel_path)))
            .unwrap_or_else(|| format!("{} ({})", edge.to_symbol_name, basename(&edge.to_file_id)));

        edges_to_render.push((from_key, to_key, from_label, to_label, edge.is_call));
    }

    let _ = writeln!(out, "```mermaid\nflowchart LR");

    let mut declared: BTreeSet<String> = BTreeSet::new();
    for t in primary_targets {
        let nid = sanitize_mermaid_id(&t.symbol.id);
        let label = escape_mermaid_label(&format!("{} ({})", t.symbol.name, basename(&t.file.rel_path)));
        let _ = writeln!(out, "    {nid}[\"{label}\"]");
        declared.insert(nid);
    }

    for (from_key, to_key, from_label, to_label, is_call) in &edges_to_render {
        let from_id = sanitize_mermaid_id(from_key);
        let to_id = sanitize_mermaid_id(to_key);
        if declared.insert(from_id.clone()) {
            let _ = writeln!(out, "    {from_id}[\"{}\"]", escape_mermaid_label(from_label));
        }
        if declared.insert(to_id.clone()) {
            let _ = writeln!(out, "    {to_id}[\"{}\"]", escape_mermaid_label(to_label));
        }
        let arrow = if *is_call { "-->" } else { "-.->" };
        let _ = writeln!(out, "    {from_id} {arrow} {to_id}");
    }

    let _ = writeln!(out, "```\n");
}

fn render_function_detail(out: &mut String, detail: &FunctionDetails<'_>, is_related: bool) {
    let sym = detail.entry.symbol;
    let file = detail.entry.file;
    let lang_tag = code_fence_lang(file.language);
    let heading_level = if is_related { "####" } else { "###" };

    let _ = writeln!(
        out,
        "{heading_level} `{}` (`{} {}` in `{}:L{}-L{}`)\n",
        sym.name,
        format_visibility(sym.visibility),
        format_symbol_kind(sym.kind),
        file.rel_path,
        sym.span.start_line,
        sym.span.end_line
    );

    if let Some(doc) = &detail.doc_comment {
        let _ = writeln!(out, "**Doc Comment:**\n");
        for line in doc.lines() {
            let _ = writeln!(out, "> {line}");
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(
        out,
        "**Full Signature:**\n\n```{lang_tag}\n{}\n```\n",
        detail.full_signature
    );

    // Input Parameters
    let _ = writeln!(out, "**Input Parameters:**\n");
    if detail.params.is_empty() {
        let _ = writeln!(out, "_None_\n");
    } else {
        let _ = writeln!(out, "| Parameter | Type | Optional / Default |");
        let _ = writeln!(out, "| --- | --- | --- |");
        for p in &detail.params {
            let opt = if p.optional_or_default.is_empty() {
                "required".to_string()
            } else {
                p.optional_or_default.clone()
            };
            let _ = writeln!(
                out,
                "| `{}` | `{}` | {} |",
                escape_table_cell(&p.name),
                escape_table_cell(&p.param_type),
                escape_table_cell(&opt)
            );
        }
        let _ = writeln!(out);
    }

    // Output / Return Type
    match &detail.return_type {
        Some(ret) if !ret.is_empty() => {
            let _ = writeln!(out, "**Output / Return Type:** `{}`\n", ret);
        }
        _ => {
            let _ = writeln!(out, "**Output / Return Type:** _Not explicitly annotated_\n");
        }
    }

    // Callers & Callees
    let _ = writeln!(out, "**Callers ({}) / Callees ({}):**\n", detail.callers.len(), detail.callees.len());
    if detail.callers.is_empty() && detail.callees.is_empty() {
        let _ = writeln!(out, "- _No direct callers or callees recorded in symbol graph._\n");
    } else {
        for c in &detail.callers {
            let verb = if c.is_call { "called by" } else { "referenced by" };
            let _ = writeln!(
                out,
                "- {} `{}` (`{}:L{}`)",
                verb, c.from_symbol_id, c.from_file_id, c.line
            );
        }
        for c in &detail.callees {
            let verb = if c.is_call { "calls" } else { "refs" };
            let _ = writeln!(
                out,
                "- {} `{}` (`{}:L{}`)",
                verb, c.to_symbol_name, c.to_file_id, c.line
            );
        }
        let _ = writeln!(out);
    }

    // Related Business Rules / Tests
    if !detail.business_rules.is_empty() {
        let _ = writeln!(out, "**Related Business Rules / Tests ({}):**\n", detail.business_rules.len());
        for rule in &detail.business_rules {
            let suite = if rule.suite.is_empty() {
                String::new()
            } else {
                format!("{} > ", rule.suite.join(" > "))
            };
            let _ = writeln!(
                out,
                "- `{}{}` (`{}:L{}-L{}`)",
                suite, rule.name, rule.file_id, rule.span.start_line, rule.span.end_line
            );
        }
        let _ = writeln!(out);
    }
}

fn escape_table_cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn extract_span_snippet(
    file: &FileNode,
    start_line: usize,
    end_line: usize,
    max_lines: usize,
    cache: &mut SourceCache<'_>,
) -> Option<String> {
    let lines = cache.get_lines(file)?;
    if lines.is_empty() {
        return None;
    }
    let start_idx = start_line.saturating_sub(1).min(lines.len().saturating_sub(1));
    let end_idx = end_line.max(start_line).min(lines.len());
    let total = end_idx.saturating_sub(start_idx);
    if total == 0 {
        return None;
    }
    let take = total.min(max_lines);
    let mut out = lines[start_idx..start_idx + take].join("\n");
    if total > max_lines {
        out.push_str("\n// ... truncated");
    }
    Some(out)
}

fn extract_doc_comment(lines: &[String], start_line: usize) -> Option<String> {
    if start_line <= 1 || lines.is_empty() {
        return None;
    }
    let mut idx = (start_line - 2).min(lines.len() - 1);
    let mut collected: Vec<String> = Vec::new();
    let mut in_block_comment = false;

    loop {
        let trimmed = lines[idx].trim();

        if in_block_comment {
            let cleaned = trimmed
                .trim_start_matches("/**")
                .trim_start_matches("/*")
                .trim_end_matches("*/")
                .trim_start_matches('*')
                .trim();
            if !cleaned.is_empty() {
                collected.push(cleaned.to_string());
            }
            if trimmed.starts_with("/**") || trimmed.starts_with("/*") {
                break;
            }
        } else if trimmed.starts_with("///") {
            collected.push(trimmed.trim_start_matches("///").trim().to_string());
        } else if trimmed.starts_with("//!") {
            collected.push(trimmed.trim_start_matches("//!").trim().to_string());
        } else if trimmed.ends_with("*/") {
            in_block_comment = true;
            let cleaned = trimmed
                .trim_start_matches("/**")
                .trim_start_matches("/*")
                .trim_end_matches("*/")
                .trim_start_matches('*')
                .trim();
            if !cleaned.is_empty() {
                collected.push(cleaned.to_string());
            }
            if trimmed.starts_with("/**") || trimmed.starts_with("/*") {
                break;
            }
        } else if trimmed.starts_with("#[") || trimmed.starts_with('@') {
            // Skip Rust attributes or TS decorators directly between doc comment and declaration
        } else {
            break;
        }

        if idx == 0 {
            break;
        }
        idx -= 1;
    }

    if collected.is_empty() {
        None
    } else {
        collected.reverse();
        Some(collected.join("\n"))
    }
}

fn extract_full_signature(lines: &[String], start_line: usize, lang: Language) -> Option<String> {
    if start_line == 0 || lines.is_empty() {
        return None;
    }
    let start_idx = start_line.saturating_sub(1);
    if start_idx >= lines.len() {
        return None;
    }
    let end_idx = (start_idx + MAX_SIGNATURE_LINES).min(lines.len());
    let mut header = String::new();
    let mut paren_depth: i32 = 0;
    let mut angle_depth: i32 = 0;
    let mut bracket_depth: i32 = 0;
    let mut brace_depth: i32 = 0;
    let mut saw_paren = false;
    let mut prev_non_ws = '\0';

    let mut in_single = false;
    let mut in_double = false;
    let mut in_backtick = false;
    let mut escape = false;

    'outer: for (offset, line) in lines[start_idx..end_idx].iter().enumerate() {
        if offset > 0 {
            header.push('\n');
        }
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let ch = chars[i];
            if escape {
                escape = false;
                header.push(ch);
                i += 1;
                continue;
            }
            if in_single || in_double || in_backtick {
                if ch == '\\' {
                    escape = true;
                } else if (in_single && ch == '\'')
                    || (in_double && ch == '"')
                    || (in_backtick && ch == '`')
                {
                    in_single = false;
                    in_double = false;
                    in_backtick = false;
                }
                header.push(ch);
                i += 1;
                continue;
            }

            // Stop at line comment only when outside signature delimiters
            if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
                break;
            }

            match ch {
                '\'' if lang != Language::Rust => in_single = true,
                '"' => in_double = true,
                '`' => in_backtick = true,
                '(' => {
                    paren_depth += 1;
                    saw_paren = true;
                }
                ')' => paren_depth = (paren_depth - 1).max(0),
                '<' => {
                    if prev_non_ws != ' ' || paren_depth > 0 || !saw_paren {
                        angle_depth += 1;
                    }
                }
                '>' => {
                    // Check for `=>` arrow function
                    if prev_non_ws == '='
                        && paren_depth == 0
                        && bracket_depth == 0
                        && brace_depth == 0
                    {
                        header.pop(); // remove '='
                        break 'outer;
                    }
                    // Check for `->` Rust return type arrow
                    if prev_non_ws == '-' {
                        // Do not decrement angle depth for `->`
                    } else if angle_depth > 0 {
                        angle_depth -= 1;
                    }
                }
                '[' => bracket_depth += 1,
                ']' => bracket_depth = (bracket_depth - 1).max(0),
                '{' => {
                    if paren_depth == 0 && angle_depth == 0 && bracket_depth == 0 && brace_depth == 0
                    {
                        let is_type_object = matches!(prev_non_ws, ':' | '|' | '&' | '=' | ',' | '<');
                        if !is_type_object {
                            break 'outer;
                        }
                    }
                    brace_depth += 1;
                }
                '}' => brace_depth = (brace_depth - 1).max(0),
                ';' => {
                    if paren_depth == 0 && angle_depth == 0 && bracket_depth == 0 && brace_depth == 0
                    {
                        break 'outer;
                    }
                }
                _ => {}
            }

            header.push(ch);
            if !ch.is_whitespace() {
                prev_non_ws = ch;
            }
            i += 1;
        }
    }

    let trimmed = header.trim().trim_end_matches('{').trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn parse_signature_io(sig: &str, lang: Language) -> (Vec<ParsedParam>, Option<String>) {
    let chars: Vec<char> = sig.chars().collect();
    // Find first '(' that belongs to the parameter list
    let Some(open_paren) = chars.iter().position(|&c| c == '(') else {
        return (vec![], None);
    };
    let Some(close_paren) = find_matching_paren(&chars, open_paren) else {
        return (vec![], None);
    };

    let params_str: String = chars[open_paren + 1..close_paren].iter().collect();
    let raw_params = split_top_level(&params_str, ',');
    let mut params = Vec::new();
    for raw in raw_params {
        let p = raw.trim();
        if p.is_empty() {
            continue;
        }
        params.push(parse_single_param(p, lang));
    }

    let after: String = chars[close_paren + 1..].iter().collect();
    let return_type = extract_return_type(after.trim(), lang);

    (params, return_type)
}

fn find_matching_paren(chars: &[char], open_idx: usize) -> Option<usize> {
    let mut paren = 0i32;
    let mut angle = 0i32;
    let mut bracket = 0i32;
    let mut brace = 0i32;
    let mut in_str: Option<char> = None;
    let mut escape = false;

    for (i, &ch) in chars.iter().enumerate().skip(open_idx) {
        if escape {
            escape = false;
            continue;
        }
        if let Some(quote) = in_str {
            if ch == '\\' {
                escape = true;
            } else if ch == quote {
                in_str = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' | '`' => in_str = Some(ch),
            '(' => paren += 1,
            ')' => {
                paren -= 1;
                if paren == 0 {
                    return Some(i);
                }
            }
            '<' => angle += 1,
            '>' => angle = (angle - 1).max(0),
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            '{' => brace += 1,
            '}' => brace = (brace - 1).max(0),
            _ => {}
        }
        let _ = (angle, bracket, brace);
    }
    None
}

fn split_top_level(input: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut paren = 0i32;
    let mut angle = 0i32;
    let mut bracket = 0i32;
    let mut brace = 0i32;
    let mut in_str: Option<char> = None;
    let mut escape = false;

    for ch in input.chars() {
        if escape {
            escape = false;
            current.push(ch);
            continue;
        }
        if let Some(quote) = in_str {
            if ch == '\\' {
                escape = true;
            } else if ch == quote {
                in_str = None;
            }
            current.push(ch);
            continue;
        }
        match ch {
            '"' | '`' => in_str = Some(ch),
            '\'' => in_str = Some(ch),
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '<' => angle += 1,
            '>' => {
                if !current.ends_with('-') && !current.ends_with('=') {
                    angle = (angle - 1).max(0);
                }
            }
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            '{' => brace += 1,
            '}' => brace = (brace - 1).max(0),
            c if c == sep && paren == 0 && angle == 0 && bracket == 0 && brace == 0 => {
                out.push(current.trim().to_string());
                current.clear();
                continue;
            }
            _ => {}
        }
        current.push(ch);
    }

    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

fn parse_single_param(raw: &str, lang: Language) -> ParsedParam {
    let trimmed = raw.trim();
    if lang == Language::Rust {
        if trimmed == "self" || trimmed == "&self" || trimmed == "&mut self" || trimmed == "mut self"
        {
            return ParsedParam {
                name: trimmed.to_string(),
                param_type: "Self".to_string(),
                optional_or_default: String::new(),
            };
        }
    }

    // Split on top-level '=' for default value (TS/JS)
    let (before_default, default_val) = match find_top_level_char(trimmed, '=') {
        Some(idx) => {
            // Avoid splitting on '=>'
            if trimmed[idx..].starts_with("=>") {
                (trimmed, None)
            } else {
                (trimmed[..idx].trim(), Some(trimmed[idx + 1..].trim()))
            }
        }
        None => (trimmed, None),
    };

    // Split on top-level ':' for type annotation
    let (raw_name, raw_type) = match find_top_level_char(before_default, ':') {
        Some(idx) => (
            before_default[..idx].trim(),
            before_default[idx + 1..].trim(),
        ),
        None => (before_default, "inferred"),
    };

    let (name, is_optional) = if let Some(stripped) = raw_name.strip_suffix('?') {
        (stripped.trim().to_string(), true)
    } else {
        (raw_name.to_string(), false)
    };

    let optional_or_default = match (is_optional, default_val) {
        (true, Some(d)) => format!("optional (default: `{d}`)"),
        (true, None) => "optional".to_string(),
        (false, Some(d)) => format!("default: `{d}`"),
        (false, None) => String::new(),
    };

    ParsedParam {
        name,
        param_type: normalize_whitespace(raw_type),
        optional_or_default,
    }
}

fn find_top_level_char(input: &str, target: char) -> Option<usize> {
    let mut paren = 0i32;
    let mut angle = 0i32;
    let mut bracket = 0i32;
    let mut brace = 0i32;
    let mut in_str: Option<char> = None;
    let mut escape = false;

    for (i, ch) in input.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if let Some(quote) = in_str {
            if ch == '\\' {
                escape = true;
            } else if ch == quote {
                in_str = None;
            }
            continue;
        }
        match ch {
            '"' | '`' => in_str = Some(ch),
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '<' => angle += 1,
            '>' => angle = (angle - 1).max(0),
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            '{' => brace += 1,
            '}' => brace = (brace - 1).max(0),
            c if c == target && paren == 0 && angle == 0 && bracket == 0 && brace == 0 => {
                return Some(i);
            }
            _ => {}
        }
    }
    None
}

fn extract_return_type(after_params: &str, lang: Language) -> Option<String> {
    if after_params.is_empty() {
        return None;
    }

    let raw = if lang == Language::Rust {
        let idx = after_params.find("->")?;
        let rest = after_params[idx + 2..].trim();
        let end = rest
            .find(" where")
            .or_else(|| rest.find('{'))
            .or_else(|| rest.find(';'))
            .unwrap_or(rest.len());
        rest[..end].trim()
    } else {
        let stripped = after_params.strip_prefix(':')?;
        let rest = stripped.trim();
        // Cut at top-level '{' (body start if not preceded by type op), '=>', or ';'
        let end = find_ts_return_type_end(rest);
        rest[..end].trim()
    };

    if raw.is_empty() {
        None
    } else {
        Some(normalize_whitespace(raw))
    }
}

fn find_ts_return_type_end(s: &str) -> usize {
    let mut paren = 0i32;
    let mut angle = 0i32;
    let mut bracket = 0i32;
    let mut brace = 0i32;
    let mut prev_non_ws = '\0';

    for (i, ch) in s.char_indices() {
        match ch {
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '<' => angle += 1,
            '>' => {
                if prev_non_ws == '=' && paren == 0 && bracket == 0 && brace == 0 {
                    return i.saturating_sub(1);
                }
                if angle > 0 {
                    angle -= 1;
                }
            }
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            '{' => {
                if paren == 0 && angle == 0 && bracket == 0 && brace == 0 {
                    let is_type_op = matches!(prev_non_ws, ':' | '|' | '&' | '=' | ',' | '<');
                    if !is_type_op {
                        return i;
                    }
                }
                brace += 1;
            }
            '}' => brace = (brace - 1).max(0),
            ';' if paren == 0 && angle == 0 && bracket == 0 && brace == 0 => return i,
            _ => {}
        }
        if !ch.is_whitespace() {
            prev_non_ws = ch;
        }
    }
    s.len()
}

fn normalize_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn collect_type_identifiers(text: &str, out: &mut BTreeSet<String>) {
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            current.push(ch);
        } else if !current.is_empty() {
            maybe_insert_type_ident(&current, out);
            current.clear();
        }
    }
    if !current.is_empty() {
        maybe_insert_type_ident(&current, out);
    }
}

fn maybe_insert_type_ident(ident: &str, out: &mut BTreeSet<String>) {
    if ident.len() <= 1 {
        return;
    }
    if ident.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(true) {
        return;
    }
    if is_ignored_type_name(ident) {
        return;
    }
    out.insert(ident.to_string());
}

fn is_ignored_type_name(name: &str) -> bool {
    matches!(
        name,
        "string"
            | "number"
            | "boolean"
            | "void"
            | "any"
            | "unknown"
            | "never"
            | "null"
            | "undefined"
            | "object"
            | "symbol"
            | "bigint"
            | "Promise"
            | "Array"
            | "ReadonlyArray"
            | "Record"
            | "Map"
            | "Set"
            | "WeakMap"
            | "WeakSet"
            | "Partial"
            | "Required"
            | "Readonly"
            | "Omit"
            | "Pick"
            | "Exclude"
            | "Extract"
            | "NonNullable"
            | "ReturnType"
            | "Parameters"
            | "InstanceType"
            | "Date"
            | "RegExp"
            | "Error"
            | "Buffer"
            | "Result"
            | "Option"
            | "Vec"
            | "String"
            | "str"
            | "usize"
            | "isize"
            | "bool"
            | "char"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "f32"
            | "f64"
            | "Self"
            | "Box"
            | "Rc"
            | "Arc"
            | "Mutex"
            | "RwLock"
            | "HashMap"
            | "HashSet"
            | "BTreeMap"
            | "BTreeSet"
            | "Cow"
            | "Path"
            | "PathBuf"
            | "OsStr"
            | "OsString"
            | "Duration"
            | "Instant"
            | "Value"
            | "inferred"
            | "pub"
            | "struct"
            | "enum"
            | "trait"
            | "interface"
            | "type"
            | "class"
            | "export"
            | "extends"
            | "implements"
            | "readonly"
            | "true"
            | "false"
            | "const"
            | "let"
            | "mut"
            | "ref"
            | "fn"
            | "impl"
            | "where"
    )
}

fn detect_env_vars(
    primary_targets: &[SymbolRefEntry<'_>],
    cache: &mut SourceCache<'_>,
) -> Vec<EnvVarHit> {
    let mut hits: Vec<EnvVarHit> = Vec::new();
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();

    for target in primary_targets {
        let Some(lines) = cache.get_lines(target.file) else {
            continue;
        };
        let fn_start = target.symbol.span.start_line;
        let fn_end = target.symbol.span.end_line;

        for (idx, line) in lines.iter().enumerate() {
            let line_no = idx + 1;
            let scope = if line_no >= fn_start && line_no <= fn_end {
                "target function"
            } else {
                "defining file"
            };
            let mut found_keys = Vec::new();
            scan_env_vars_in_line(line, &mut found_keys);
            for key in found_keys {
                let dedup = (key.clone(), target.file.rel_path.clone());
                if seen.insert(dedup) {
                    hits.push(EnvVarHit {
                        key,
                        file_rel_path: target.file.rel_path.clone(),
                        line: line_no,
                        source_scope: scope,
                    });
                }
            }
        }
    }

    hits.sort_by(|a, b| {
        a.key
            .cmp(&b.key)
            .then_with(|| a.file_rel_path.cmp(&b.file_rel_path))
            .then_with(|| a.line.cmp(&b.line))
    });
    hits
}

fn scan_env_vars_in_line(line: &str, out: &mut Vec<String>) {
    // process.env.KEY / process.env["KEY"] / process.env['KEY']
    for marker in ["process.env.", "import.meta.env."] {
        let mut rest = line;
        while let Some(pos) = rest.find(marker) {
            let after = &rest[pos + marker.len()..];
            let key: String = after
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !key.is_empty() {
                out.push(key);
            }
            rest = after;
        }
    }

    for marker in ["process.env[\"", "process.env['"] {
        let quote = if marker.ends_with('"') { '"' } else { '\'' };
        scan_quoted_after_marker(line, marker, quote, out);
    }

    // Rust env access
    for marker in [
        "std::env::var(\"",
        "env::var(\"",
        "env!(\"",
        "option_env!(\"",
    ] {
        scan_quoted_after_marker(line, marker, '"', out);
    }

    // config.get("KEY") / configService.get('KEY')
    let lower = line.to_ascii_lowercase();
    if lower.contains("config") {
        for (marker, quote) in [(".get(\"", '"'), (".get('", '\'')] {
            let mut rest = line;
            let mut rest_lower = lower.as_str();
            while let Some(pos) = rest_lower.find(marker) {
                let prefix_lower = &lower[..lower.len() - rest_lower.len() + pos];
                if prefix_lower.contains("config") {
                    let after = &rest[pos + marker.len()..];
                    if let Some(end_q) = after.find(quote) {
                        let key = &after[..end_q];
                        if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') {
                            out.push(key.to_string());
                        }
                    }
                }
                rest = &rest[pos + marker.len()..];
                rest_lower = &rest_lower[pos + marker.len()..];
            }
        }
    }
}

fn scan_quoted_after_marker(line: &str, marker: &str, quote: char, out: &mut Vec<String>) {
    let mut rest = line;
    while let Some(pos) = rest.find(marker) {
        let after = &rest[pos + marker.len()..];
        if let Some(end_q) = after.find(quote) {
            let key = &after[..end_q];
            if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                out.push(key.to_string());
            }
        }
        rest = after;
    }
}

fn is_config_like_path(rel_path: &str) -> bool {
    let lower = rel_path.to_ascii_lowercase();
    lower.contains("config")
        || lower.contains("env")
        || lower.contains("constant")
        || lower.contains("setting")
        || lower.contains("option")
}

fn detect_config_constants<'a>(
    map: &'a ProjectMap,
    primary_targets: &[SymbolRefEntry<'a>],
    by_id: &HashMap<&str, SymbolRefEntry<'a>>,
    files_by_id: &HashMap<&str, &'a FileNode>,
) -> Vec<SymbolRefEntry<'a>> {
    let mut result: Vec<SymbolRefEntry<'a>> = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();

    let primary_ids: BTreeSet<&str> = primary_targets
        .iter()
        .map(|t| t.symbol.id.as_str())
        .collect();

    // 1. Const / Variable symbols referenced via map.symbol_edges from primary targets
    for edge in &map.symbol_edges {
        if result.len() >= MAX_CONST_ITEMS {
            break;
        }
        if !primary_ids.contains(edge.from_symbol_id.as_str()) {
            continue;
        }
        if let Some(&entry) = by_id.get(edge.to_symbol_id.as_str()) {
            if matches!(entry.symbol.kind, SymbolKind::Const | SymbolKind::Variable)
                && seen.insert(entry.symbol.id.as_str())
            {
                result.push(entry);
            }
        }
    }

    // 2. Const / Variable symbols referenced via sym.references
    for target in primary_targets {
        if result.len() >= MAX_CONST_ITEMS {
            break;
        }
        for r in &target.symbol.references {
            if let Some(tid) = &r.target_symbol_id {
                if let Some(&entry) = by_id.get(tid.as_str()) {
                    if matches!(entry.symbol.kind, SymbolKind::Const | SymbolKind::Variable)
                        && seen.insert(entry.symbol.id.as_str())
                    {
                        result.push(entry);
                    }
                }
            }
        }
    }

    // 3. Const / Variable symbols defined in imported config-like files
    for target in primary_targets {
        if result.len() >= MAX_CONST_ITEMS {
            break;
        }
        for imp in &target.file.imports {
            let Some(resolved_id) = &imp.resolved_file_id else {
                continue;
            };
            let Some(&imp_file) = files_by_id.get(resolved_id.as_str()) else {
                continue;
            };
            if !is_config_like_path(&imp_file.rel_path) {
                continue;
            }
            for sym in &imp_file.symbols {
                if result.len() >= MAX_CONST_ITEMS {
                    break;
                }
                if matches!(sym.kind, SymbolKind::Const | SymbolKind::Variable)
                    && seen.insert(sym.id.as_str())
                {
                    result.push(SymbolRefEntry {
                        file: imp_file,
                        symbol: sym,
                    });
                }
            }
        }
    }

    result
}
