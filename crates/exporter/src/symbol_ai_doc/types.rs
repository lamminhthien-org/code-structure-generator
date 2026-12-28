use std::collections::{BTreeSet, HashMap};

use csg_core::{FileNode, ProjectMap, SymbolKind};

use super::source::SourceCache;
use super::{EnvVarHit, SymbolRefEntry, MAX_CONST_ITEMS};

pub(super) fn is_data_structure_kind(kind: SymbolKind) -> bool {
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

pub(super) fn collect_type_identifiers(text: &str, out: &mut BTreeSet<String>) {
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

pub(super) fn detect_env_vars(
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
                        if !key.is_empty()
                            && key
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
                        {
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

pub(super) fn detect_config_constants<'a>(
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
