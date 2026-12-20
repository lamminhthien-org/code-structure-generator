use std::collections::{BTreeMap, HashMap};

use csg_core::{ExportKind, FileNode, Language, ProjectMap, SymbolKind, Visibility};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolHubInfo {
    pub symbol_id: String,
    pub name: String,
    pub kind: SymbolKind,
    pub file_id: String,
    pub start_line: usize,
    pub in_refs: usize,
    pub out_refs: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregatedSymbolEdge {
    pub from_id: String,
    pub from_label: String,
    pub to_id: String,
    pub to_label: String,
    pub count: usize,
    pub has_call: bool,
}

pub struct SymbolReferenceSummary {
    pub hubs: Vec<SymbolHubInfo>,
    pub edges: Vec<AggregatedSymbolEdge>,
}

/// Compute symbol-level reference hubs and aggregated symbol-to-symbol edges
/// from `map.files` and `map.symbol_edges`.
pub fn compute_symbol_reference_summary(map: &ProjectMap) -> SymbolReferenceSummary {
    struct SymMeta<'a> {
        id: &'a str,
        name: &'a str,
        kind: SymbolKind,
        file_id: &'a str,
        start_line: usize,
    }

    let mut by_id: HashMap<&str, SymMeta<'_>> = HashMap::new();
    let mut by_file_and_name: HashMap<(&str, &str), &str> = HashMap::new();

    for file in &map.files {
        for sym in &file.symbols {
            by_id.insert(
                sym.id.as_str(),
                SymMeta {
                    id: sym.id.as_str(),
                    name: sym.name.as_str(),
                    kind: sym.kind,
                    file_id: file.id.as_str(),
                    start_line: sym.span.start_line,
                },
            );
            by_file_and_name.insert((file.id.as_str(), sym.name.as_str()), sym.id.as_str());
        }
    }

    let mut edge_map: BTreeMap<(&str, &str), (usize, bool)> = BTreeMap::new();
    for edge in &map.symbol_edges {
        let Some(from_meta) = by_id.get(edge.from_symbol_id.as_str()) else {
            continue;
        };
        let to_id = if !edge.to_symbol_id.is_empty() && by_id.contains_key(edge.to_symbol_id.as_str())
        {
            edge.to_symbol_id.as_str()
        } else if let Some(&resolved) =
            by_file_and_name.get(&(edge.to_file_id.as_str(), edge.to_symbol_name.as_str()))
        {
            resolved
        } else {
            continue;
        };

        if from_meta.id == to_id {
            continue;
        }

        let entry = edge_map.entry((from_meta.id, to_id)).or_insert((0, false));
        entry.0 += 1;
        if edge.is_call {
            entry.1 = true;
        }
    }

    let mut in_counts: HashMap<&str, usize> = HashMap::new();
    let mut out_counts: HashMap<&str, usize> = HashMap::new();
    let mut edges: Vec<AggregatedSymbolEdge> = Vec::with_capacity(edge_map.len());

    for ((from_id, to_id), (count, has_call)) in edge_map {
        *out_counts.entry(from_id).or_insert(0) += 1;
        *in_counts.entry(to_id).or_insert(0) += 1;

        let from_meta = &by_id[from_id];
        let to_meta = &by_id[to_id];
        edges.push(AggregatedSymbolEdge {
            from_id: from_id.to_string(),
            from_label: format!(
                "{} {} ({})",
                format_symbol_kind(from_meta.kind),
                from_meta.name,
                from_meta.file_id.rsplit('/').next().unwrap_or(from_meta.file_id)
            ),
            to_id: to_id.to_string(),
            to_label: format!(
                "{} {} ({})",
                format_symbol_kind(to_meta.kind),
                to_meta.name,
                to_meta.file_id.rsplit('/').next().unwrap_or(to_meta.file_id)
            ),
            count,
            has_call,
        });
    }

    edges.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.from_id.cmp(&b.from_id))
            .then_with(|| a.to_id.cmp(&b.to_id))
    });

    let mut hubs: Vec<SymbolHubInfo> = by_id
        .values()
        .filter_map(|meta| {
            let in_refs = in_counts.get(meta.id).copied().unwrap_or(0);
            let out_refs = out_counts.get(meta.id).copied().unwrap_or(0);
            if in_refs == 0 && out_refs == 0 {
                return None;
            }
            Some(SymbolHubInfo {
                symbol_id: meta.id.to_string(),
                name: meta.name.to_string(),
                kind: meta.kind,
                file_id: meta.file_id.to_string(),
                start_line: meta.start_line,
                in_refs,
                out_refs,
            })
        })
        .collect();

    hubs.sort_by(|a, b| {
        b.in_refs
            .cmp(&a.in_refs)
            .then_with(|| b.out_refs.cmp(&a.out_refs))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.file_id.cmp(&b.file_id))
    });

    SymbolReferenceSummary { hubs, edges }
}

/// Group a relative file path into a deterministic top-level module/crate/package directory.
///
/// Examples:
/// - `crates/core/src/model.rs` -> `crates/core`
/// - `src/components/Button.tsx` -> `src/components`
/// - `src/main.rs` -> `src`
/// - `index.ts` -> `root`
pub fn module_group_for_path(rel_path: &str) -> String {
    let normalized = rel_path.replace('\\', "/");
    let trimmed = normalized.trim_start_matches("./").trim_matches('/');
    let parts: Vec<&str> = trimmed.split('/').filter(|s| !s.is_empty()).collect();

    if parts.len() <= 1 {
        return "root".to_string();
    }

    // Directories excluding the filename.
    let dirs = &parts[..parts.len() - 1];
    if dirs.len() == 1 {
        dirs[0].to_string()
    } else {
        format!("{}/{}", dirs[0], dirs[1])
    }
}

/// Convert a module group name into a deterministic, filesystem-safe slug.
pub fn slugify_module(module_name: &str) -> String {
    let mut slug = String::with_capacity(module_name.len());
    let mut prev_dash = false;

    for ch in module_name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }

    while slug.ends_with('-') {
        slug.pop();
    }

    if slug.is_empty() {
        "module".to_string()
    } else {
        slug
    }
}

/// Group all files in a `ProjectMap` by module name in deterministic sorted order.
pub fn group_files_by_module(map: &ProjectMap) -> BTreeMap<String, Vec<&FileNode>> {
    let mut grouped: BTreeMap<String, Vec<&FileNode>> = BTreeMap::new();
    for file in &map.files {
        let module = module_group_for_path(&file.rel_path);
        grouped.entry(module).or_default().push(file);
    }
    for files in grouped.values_mut() {
        files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path).then_with(|| a.id.cmp(&b.id)));
    }
    grouped
}

/// Sanitize an arbitrary path or module name into a valid Mermaid node identifier.
pub fn sanitize_mermaid_id(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    out.push_str("n_");
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    out
}

/// Escape characters that can break Mermaid `["..."]` labels.
pub fn escape_mermaid_label(raw: &str) -> String {
    raw.replace('"', "'")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn format_language(lang: Language) -> &'static str {
    match lang {
        Language::TypeScript => "TypeScript",
        Language::Tsx => "TSX",
        Language::JavaScript => "JavaScript",
        Language::Jsx => "JSX",
        Language::Rust => "Rust",
    }
}

pub fn format_symbol_kind(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Function => "fn",
        SymbolKind::Method => "method",
        SymbolKind::Class => "class",
        SymbolKind::Struct => "struct",
        SymbolKind::Enum => "enum",
        SymbolKind::Trait => "trait",
        SymbolKind::Interface => "interface",
        SymbolKind::TypeAlias => "type",
        SymbolKind::Const => "const",
        SymbolKind::Module => "mod",
        SymbolKind::Variable => "var",
    }
}

pub fn format_visibility(vis: Visibility) -> &'static str {
    match vis {
        Visibility::Public => "pub",
        Visibility::Crate => "pub(crate)",
        Visibility::Private => "private",
    }
}

pub fn format_export_kind(kind: ExportKind) -> &'static str {
    match kind {
        ExportKind::Named => "named",
        ExportKind::Default => "default",
        ExportKind::ReExport => "re-export",
        ExportKind::Wildcard => "wildcard",
    }
}
