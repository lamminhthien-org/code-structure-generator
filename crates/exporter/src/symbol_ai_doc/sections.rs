use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

use csg_core::{FileNode, ProjectMap};

use crate::util::format_symbol_kind;

use super::render::{code_fence_lang, collect_languages, render_function_detail, render_mermaid_flow};
use super::source::{extract_span_snippet, full_path_for, SourceCache};
use super::{
    EnvVarHit, FunctionDetails, SymbolRefEntry, MAX_CONST_SNIPPET_LINES, MAX_TYPE_SNIPPET_LINES,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn render_document<'a>(
    map: &'a ProjectMap,
    max_hops: usize,
    primary_targets: &[SymbolRefEntry<'a>],
    related_targets: &[SymbolRefEntry<'a>],
    related_id_set: &BTreeSet<&'a str>,
    primary_details: &[FunctionDetails<'a>],
    related_details: &[FunctionDetails<'a>],
    data_structures: &[SymbolRefEntry<'a>],
    env_vars: &[EnvVarHit],
    config_consts: &[SymbolRefEntry<'a>],
    file_roles: &BTreeMap<&'a str, (&'a FileNode, BTreeSet<&'static str>)>,
    by_id: &HashMap<&'a str, SymbolRefEntry<'a>>,
    cache: &mut SourceCache,
) -> String {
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

    let languages = collect_languages(primary_targets, related_targets);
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
    render_mermaid_flow(&mut out, map, primary_targets, related_id_set, by_id);

    // Section 3: Function Specifications
    let _ = writeln!(
        out,
        "## 3. Function Specifications (Input / Output & Behavior)\n"
    );
    if primary_details.len() > 1 || !related_details.is_empty() {
        let _ = writeln!(out, "### Primary Target Functions\n");
    }
    for detail in primary_details {
        render_function_detail(&mut out, detail, false);
    }

    if !related_details.is_empty() {
        let _ = writeln!(out, "### Related Connected Symbols\n");
        for detail in related_details {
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
        for entry in data_structures {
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
                cache,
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
            for ev in env_vars {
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
            for entry in config_consts {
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
                    cache,
                )
                .unwrap_or_else(|| entry.symbol.signature.clone());
                let _ = writeln!(out, "```{lang_tag}\n{snippet}\n```\n");
            }
        }
    }

    out
}
