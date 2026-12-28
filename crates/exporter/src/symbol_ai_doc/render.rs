use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;

use csg_core::{BusinessRule, Language, ProjectMap, ReferenceEdge};

use crate::util::{
    escape_mermaid_label, format_language, format_symbol_kind, format_visibility,
    sanitize_mermaid_id,
};

use super::signature::parse_signature_io;
use super::source::{extract_doc_comment, extract_full_signature, SourceCache};
use super::{FunctionDetails, SymbolRefEntry, MAX_MERMAID_EDGES};

pub(super) fn code_fence_lang(lang: Language) -> &'static str {
    match lang {
        Language::TypeScript => "ts",
        Language::Tsx => "tsx",
        Language::JavaScript => "js",
        Language::Jsx => "jsx",
        Language::Rust => "rust",
    }
}

pub(super) fn collect_languages(
    primary: &[SymbolRefEntry<'_>],
    related: &[SymbolRefEntry<'_>],
) -> Vec<&'static str> {
    let mut langs = BTreeSet::new();
    for entry in primary.iter().chain(related.iter()) {
        langs.insert(entry.file.language);
    }
    langs.into_iter().map(format_language).collect()
}

pub(super) fn build_function_details<'a>(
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

pub(super) fn render_mermaid_flow(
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
        let label =
            escape_mermaid_label(&format!("{} ({})", t.symbol.name, basename(&t.file.rel_path)));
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

pub(super) fn render_function_detail(
    out: &mut String,
    detail: &FunctionDetails<'_>,
    is_related: bool,
) {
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
    let _ = writeln!(
        out,
        "**Callers ({}) / Callees ({}):**\n",
        detail.callers.len(),
        detail.callees.len()
    );
    if detail.callers.is_empty() && detail.callees.is_empty() {
        let _ = writeln!(out, "- _No direct callers or callees recorded in symbol graph._\n");
    } else {
        for c in &detail.callers {
            let verb = if c.is_call {
                "called by"
            } else {
                "referenced by"
            };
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
        let _ = writeln!(
            out,
            "**Related Business Rules / Tests ({}):**\n",
            detail.business_rules.len()
        );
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
