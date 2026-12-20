use std::fmt::Write as _;

use csg_core::{impact_analysis, FileNode, ProjectMap, SymbolNode};

use crate::util::{format_export_kind, format_language, format_symbol_kind, format_visibility};

enum MatchedTarget<'a> {
    File(&'a FileNode),
    Symbol {
        file: &'a FileNode,
        symbol: &'a SymbolNode,
    },
}

/// Match `target` against a file path (exact or suffix) or symbol name, run `impact_analysis`,
/// and render a compact, token-efficient Markdown knowledge slice.
pub fn render_focused_context(
    map: &ProjectMap,
    target: &str,
    max_hops: usize,
) -> Result<String, String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("Target must not be empty".to_string());
    }

    let matched = resolve_target(map, trimmed)
        .ok_or_else(|| format!("Target '{}' not found in project map", trimmed))?;

    let (target_file, matched_symbol) = match matched {
        MatchedTarget::File(f) => (f, None),
        MatchedTarget::Symbol { file, symbol } => (file, Some(symbol)),
    };

    let impact = impact_analysis(map, &target_file.id, max_hops);

    let mut out = String::new();
    match matched_symbol {
        Some(sym) => {
            let _ = writeln!(
                out,
                "# Focused Context: `{}` (in `{}`)\n",
                sym.name, target_file.rel_path
            );
            let _ = writeln!(
                out,
                "- **Kind:** {} | **Visibility:** {} | **Span:** `L{}-L{}` | **Hops:** {}",
                format_symbol_kind(sym.kind),
                format_visibility(sym.visibility),
                sym.span.start_line,
                sym.span.end_line,
                max_hops
            );
            let _ = writeln!(out, "- **Signature:** `{}`\n", sym.signature);
        }
        None => {
            let _ = writeln!(out, "# Focused Context: `{}`\n", target_file.rel_path);
            let _ = writeln!(
                out,
                "- **Language:** {} | **Lines:** {} | **Hops:** {}\n",
                format_language(target_file.language),
                target_file.line_count,
                max_hops
            );
        }
    }

    // Target File Exports & Signatures
    let _ = writeln!(out, "## Target File Details (`{}`)\n", target_file.rel_path);
    if !target_file.exports.is_empty() {
        let _ = writeln!(out, "**Exports:**");
        for exp in &target_file.exports {
            let _ = writeln!(
                out,
                "- `{}` ({}, L{})",
                exp.name,
                format_export_kind(exp.kind),
                exp.line
            );
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "**Symbols:**");
    if target_file.symbols.is_empty() {
        let _ = writeln!(out, "_None_\n");
    } else {
        for sym in &target_file.symbols {
            let marker = if matched_symbol.map(|s| s.id == sym.id).unwrap_or(false) {
                " **[TARGET]**"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "- `L{}-L{}` `[{} {}]` `{}`{}",
                sym.span.start_line,
                sym.span.end_line,
                format_visibility(sym.visibility),
                format_symbol_kind(sym.kind),
                sym.signature,
                marker
            );
        }
        let _ = writeln!(out);
    }

    // Upstream Dependencies
    let _ = writeln!(
        out,
        "## Upstream Dependencies ({} files within {} hops)\n",
        impact.upstream.len(),
        max_hops
    );
    if impact.upstream.is_empty() {
        let _ = writeln!(out, "_None_\n");
    } else {
        for dep in &impact.upstream {
            let _ = writeln!(out, "- `{}`", dep);
        }
        let _ = writeln!(out);
    }

    // Downstream Blast Radius
    let _ = writeln!(
        out,
        "## Downstream Blast Radius ({} files within {} hops)\n",
        impact.downstream.len(),
        max_hops
    );
    if impact.downstream.is_empty() {
        let _ = writeln!(out, "_None_\n");
    } else {
        for dep in &impact.downstream {
            let _ = writeln!(out, "- `{}`", dep);
        }
        let _ = writeln!(out);
    }

    // Callers
    let mut callers = impact.callers;
    if let Some(sym) = matched_symbol {
        let sym_callers: Vec<_> = callers
            .iter()
            .filter(|e| e.to_symbol_id == sym.id || e.to_symbol_name == sym.name)
            .cloned()
            .collect();
        if !sym_callers.is_empty() {
            callers = sym_callers;
        }
    }
    callers.sort_by(|a, b| {
        a.from_file_id
            .cmp(&b.from_file_id)
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.from_symbol_id.cmp(&b.from_symbol_id))
    });

    let _ = writeln!(out, "## Callers ({})\n", callers.len());
    if callers.is_empty() {
        let _ = writeln!(out, "_None_\n");
    } else {
        for c in &callers {
            let verb = if c.is_call { "calls" } else { "refs" };
            let _ = writeln!(
                out,
                "- `{}` (`{}` L{}) {} `{}`",
                c.from_symbol_id, c.from_file_id, c.line, verb, c.to_symbol_name
            );
        }
        let _ = writeln!(out);
    }

    // Callees
    let mut callees = impact.callees;
    if let Some(sym) = matched_symbol {
        let sym_callees: Vec<_> = callees
            .iter()
            .filter(|e| e.from_symbol_id == sym.id)
            .cloned()
            .collect();
        if !sym_callees.is_empty() {
            callees = sym_callees;
        }
    }
    callees.sort_by(|a, b| {
        a.line
            .cmp(&b.line)
            .then_with(|| a.to_file_id.cmp(&b.to_file_id))
            .then_with(|| a.to_symbol_name.cmp(&b.to_symbol_name))
    });

    let _ = writeln!(out, "## Callees ({})\n", callees.len());
    if callees.is_empty() {
        let _ = writeln!(out, "_None_\n");
    } else {
        for c in &callees {
            let verb = if c.is_call { "calls" } else { "refs" };
            let _ = writeln!(
                out,
                "- `L{}` `{}` {} `{}` in `{}`",
                c.line, c.from_symbol_id, verb, c.to_symbol_name, c.to_file_id
            );
        }
        let _ = writeln!(out);
    }

    Ok(out)
}

fn resolve_target<'a>(map: &'a ProjectMap, target: &str) -> Option<MatchedTarget<'a>> {
    let normalized = target.replace('\\', "/");

    // 1. Exact file id or rel_path
    if let Some(file) = map
        .files
        .iter()
        .find(|f| f.id == normalized || f.rel_path == normalized)
    {
        return Some(MatchedTarget::File(file));
    }

    // 2. Suffix file path match (bounded by '/')
    let suffix_with_slash = format!("/{}", normalized.trim_start_matches('/'));
    if let Some(file) = map
        .files
        .iter()
        .find(|f| f.rel_path.ends_with(&suffix_with_slash))
    {
        return Some(MatchedTarget::File(file));
    }

    // 3. Exact symbol id
    for file in &map.files {
        if let Some(sym) = file.symbols.iter().find(|s| s.id == target) {
            return Some(MatchedTarget::Symbol { file, symbol: sym });
        }
    }

    // 4. Exact symbol name (case-sensitive)
    for file in &map.files {
        if let Some(sym) = file.symbols.iter().find(|s| s.name == target) {
            return Some(MatchedTarget::Symbol { file, symbol: sym });
        }
    }

    // 5. Case-insensitive symbol name fallback
    let lower = target.to_ascii_lowercase();
    for file in &map.files {
        if let Some(sym) = file
            .symbols
            .iter()
            .find(|s| s.name.to_ascii_lowercase() == lower)
        {
            return Some(MatchedTarget::Symbol { file, symbol: sym });
        }
    }

    None
}
