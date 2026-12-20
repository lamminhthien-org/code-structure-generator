use std::collections::BTreeMap;

use csg_core::{ExportKind, FileNode, Language, ProjectMap, SymbolKind, Visibility};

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
