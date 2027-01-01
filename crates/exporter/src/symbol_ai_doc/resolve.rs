use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use csg_core::{FileNode, ProjectMap};

use super::source::{extract_span_snippet, SourceCache};
use super::types::collect_type_identifiers;
use super::{
    FunctionDetails, SymbolRefEntry, MAX_DATA_STRUCTURES, MAX_RELATED_SYMBOLS,
    MAX_TYPE_SNIPPET_LINES,
};

pub(super) fn resolve_primary_targets<'a>(
    symbol_ids: &[String],
    by_id: &HashMap<&str, SymbolRefEntry<'a>>,
    by_name: &HashMap<&str, Vec<SymbolRefEntry<'a>>>,
) -> Result<Vec<SymbolRefEntry<'a>>, String> {
    let mut primary_targets: Vec<SymbolRefEntry<'a>> = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();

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
            if seen.insert(entry.symbol.id.as_str()) {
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

    Ok(primary_targets)
}

pub(super) fn expand_related_symbols<'a>(
    map: &'a ProjectMap,
    primary_targets: &[SymbolRefEntry<'a>],
    by_id: &HashMap<&'a str, SymbolRefEntry<'a>>,
    max_hops: usize,
) -> (Vec<SymbolRefEntry<'a>>, BTreeSet<&'a str>) {
    let mut related_targets: Vec<SymbolRefEntry<'a>> = Vec::new();
    let mut related_id_set: BTreeSet<&'a str> = BTreeSet::new();

    let mut adj: HashMap<&'a str, Vec<&'a str>> = HashMap::new();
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

    let mut visited: BTreeSet<&'a str> = BTreeSet::new();
    let mut queue: VecDeque<(&'a str, usize)> = VecDeque::new();
    for t in primary_targets {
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

    (related_targets, related_id_set)
}

pub(super) fn resolve_data_structures<'a>(
    primary_details: &[FunctionDetails<'a>],
    related_details: &[FunctionDetails<'a>],
    type_symbols_by_name: &HashMap<&str, Vec<SymbolRefEntry<'a>>>,
    cache: &mut SourceCache,
) -> Vec<SymbolRefEntry<'a>> {
    let mut type_candidates: BTreeSet<String> = BTreeSet::new();
    for detail in primary_details.iter().chain(related_details.iter()) {
        for p in &detail.params {
            collect_type_identifiers(&p.param_type, &mut type_candidates);
        }
        if let Some(ret) = &detail.return_type {
            collect_type_identifiers(ret, &mut type_candidates);
        }
    }

    let mut data_structures: Vec<SymbolRefEntry<'a>> = Vec::new();
    let mut seen_type_ids: BTreeSet<&'a str> = BTreeSet::new();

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
            cache,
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

    data_structures
}

pub(super) fn build_file_roles<'a>(
    primary_targets: &[SymbolRefEntry<'a>],
    related_targets: &[SymbolRefEntry<'a>],
    primary_details: &[FunctionDetails<'a>],
    data_structures: &[SymbolRefEntry<'a>],
    config_consts: &[SymbolRefEntry<'a>],
    files_by_id: &HashMap<&str, &'a FileNode>,
) -> BTreeMap<&'a str, (&'a FileNode, BTreeSet<&'static str>)> {
    let mut file_roles: BTreeMap<&'a str, (&'a FileNode, BTreeSet<&'static str>)> = BTreeMap::new();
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

    for t in primary_targets {
        add_role(&mut file_roles, t.file, "Target Function");
    }
    for t in related_targets {
        add_role(&mut file_roles, t.file, "Related Symbol");
    }
    for d in primary_details {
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
    for ds in data_structures {
        add_role(&mut file_roles, ds.file, "Data Structure");
    }
    for cc in config_consts {
        add_role(&mut file_roles, cc.file, "Config / Constant");
    }

    file_roles
}
