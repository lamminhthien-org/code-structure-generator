use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use chrono::Utc;
use petgraph::algo::tarjan_scc;
use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::Direction;
use serde::{Deserialize, Serialize};

use crate::model::{
    BusinessRule, DependencyEdge, FileNode, HubMetric, Language, ProjectMap, ProjectMetrics,
    ReferenceEdge,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpactResult {
    pub target_file_id: String,
    pub max_hops: usize,
    /// Files that `target_file_id` transitively depends on (outbound edges).
    pub upstream: Vec<String>,
    /// Files that transitively depend on `target_file_id` (inbound / blast radius).
    pub downstream: Vec<String>,
    /// Symbol references pointing into `target_file_id`.
    pub callers: Vec<ReferenceEdge>,
    /// Symbol references originating from `target_file_id`.
    pub callees: Vec<ReferenceEdge>,
}

/// Build a complete [`ProjectMap`] from analyzed [`FileNode`]s and diagnostics,
/// computing file dependency edges, symbol reference edges, external dependencies,
/// and graph metrics (cycles, entry points, orphan files, top hubs).
pub fn build_project_map(
    root_path: impl Into<String>,
    mut files: Vec<FileNode>,
    diagnostics: Vec<String>,
) -> ProjectMap {
    files.sort_by(|a, b| a.id.cmp(&b.id));

    let mut graph: DiGraph<String, ()> = DiGraph::new();
    let mut id_to_idx: HashMap<String, NodeIndex> = HashMap::with_capacity(files.len());
    let mut languages_set: BTreeSet<Language> = BTreeSet::new();
    let mut external_deps_set: BTreeSet<String> = BTreeSet::new();

    for file in &files {
        languages_set.insert(file.language);
        let idx = graph.add_node(file.id.clone());
        id_to_idx.insert(file.id.clone(), idx);
    }

    let mut file_edges: Vec<DependencyEdge> = Vec::new();
    let mut seen_graph_edges: HashSet<(NodeIndex, NodeIndex)> = HashSet::new();
    let mut symbol_edges: Vec<ReferenceEdge> = Vec::new();
    let mut business_rules: Vec<BusinessRule> = Vec::new();
    let mut total_symbols: usize = 0;

    for file in &files {
        total_symbols += file.symbols.len();
        business_rules.extend(file.business_rules.iter().cloned());

        let from_idx = id_to_idx[&file.id];
        for imp in &file.imports {
            if let Some(pkg) = &imp.external_package {
                if !pkg.is_empty() {
                    external_deps_set.insert(pkg.clone());
                }
            }
            if let Some(target_id) = &imp.resolved_file_id {
                if let Some(&to_idx) = id_to_idx.get(target_id) {
                    file_edges.push(DependencyEdge {
                        from_file_id: file.id.clone(),
                        to_file_id: target_id.clone(),
                        specifier: imp.raw_specifier.clone(),
                        imported_names: imp.imported_names.clone(),
                    });
                    if from_idx != to_idx && seen_graph_edges.insert((from_idx, to_idx)) {
                        graph.add_edge(from_idx, to_idx, ());
                    }
                }
            }
        }

        for sym in &file.symbols {
            for sym_ref in &sym.references {
                if let Some(target_file_id) = &sym_ref.target_file_id {
                    symbol_edges.push(ReferenceEdge {
                        from_file_id: file.id.clone(),
                        from_symbol_id: sym.id.clone(),
                        to_file_id: target_file_id.clone(),
                        to_symbol_id: sym_ref.target_symbol_id.clone().unwrap_or_default(),
                        to_symbol_name: sym_ref.target_name.clone(),
                        line: sym_ref.line,
                        is_call: sym_ref.is_call,
                    });
                }
            }
        }
    }

    // Tarjan strongly connected components for cycle detection (SCCs with len > 1).
    let mut cycles: Vec<Vec<String>> = tarjan_scc(&graph)
        .into_iter()
        .filter(|scc| scc.len() > 1)
        .map(|scc| {
            let mut cycle: Vec<String> = scc.into_iter().map(|idx| graph[idx].clone()).collect();
            cycle.sort();
            cycle
        })
        .collect();
    cycles.sort();

    let mut entry_points: Vec<String> = Vec::new();
    let mut orphan_files: Vec<String> = Vec::new();
    let mut hubs: Vec<HubMetric> = Vec::with_capacity(files.len());

    for file in &files {
        let idx = id_to_idx[&file.id];
        let in_degree = graph.neighbors_directed(idx, Direction::Incoming).count();
        let out_degree = graph.neighbors_directed(idx, Direction::Outgoing).count();

        if in_degree == 0 && out_degree > 0 {
            entry_points.push(file.id.clone());
        } else if in_degree == 0 && out_degree == 0 {
            orphan_files.push(file.id.clone());
        }

        hubs.push(HubMetric {
            file_id: file.id.clone(),
            in_degree,
            out_degree,
        });
    }

    hubs.sort_by(|a, b| {
        b.in_degree
            .cmp(&a.in_degree)
            .then_with(|| b.out_degree.cmp(&a.out_degree))
            .then_with(|| a.file_id.cmp(&b.file_id))
    });

    business_rules.sort_by(|a, b| {
        a.file_id
            .cmp(&b.file_id)
            .then_with(|| a.span.start_line.cmp(&b.span.start_line))
            .then_with(|| a.name.cmp(&b.name))
    });

    let metrics = ProjectMetrics {
        total_files: files.len(),
        total_symbols,
        total_edges: file_edges.len(),
        total_business_rules: business_rules.len(),
        cycles,
        entry_points,
        orphan_files,
        top_hubs: hubs,
    };

    ProjectMap {
        root_path: root_path.into(),
        scanned_at: Utc::now().to_rfc3339(),
        languages: languages_set.into_iter().collect(),
        files,
        file_edges,
        symbol_edges,
        business_rules,
        external_deps: external_deps_set.into_iter().collect(),
        diagnostics,
        metrics,
    }
}

/// Perform N-hop upstream (dependencies) and downstream (reverse-dependencies / blast radius)
/// impact analysis for `target_file_id`, along with direct symbol callers and callees.
pub fn impact_analysis(map: &ProjectMap, target_file_id: &str, max_hops: usize) -> ImpactResult {
    let mut outgoing: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut incoming: HashMap<&str, Vec<&str>> = HashMap::new();

    for edge in &map.file_edges {
        if edge.from_file_id == edge.to_file_id {
            continue;
        }
        outgoing
            .entry(edge.from_file_id.as_str())
            .or_default()
            .push(edge.to_file_id.as_str());
        incoming
            .entry(edge.to_file_id.as_str())
            .or_default()
            .push(edge.from_file_id.as_str());
    }

    let upstream = bfs_hops(target_file_id, &outgoing, max_hops);
    let downstream = bfs_hops(target_file_id, &incoming, max_hops);

    let callers: Vec<ReferenceEdge> = map
        .symbol_edges
        .iter()
        .filter(|e| e.to_file_id == target_file_id)
        .cloned()
        .collect();

    let callees: Vec<ReferenceEdge> = map
        .symbol_edges
        .iter()
        .filter(|e| e.from_file_id == target_file_id)
        .cloned()
        .collect();

    ImpactResult {
        target_file_id: target_file_id.to_string(),
        max_hops,
        upstream,
        downstream,
        callers,
        callees,
    }
}

fn bfs_hops(start: &str, adj: &HashMap<&str, Vec<&str>>, max_hops: usize) -> Vec<String> {
    if max_hops == 0 {
        return Vec::new();
    }

    let mut visited: HashSet<&str> = HashSet::new();
    let mut result: BTreeSet<String> = BTreeSet::new();
    let mut queue: VecDeque<(&str, usize)> = VecDeque::new();

    visited.insert(start);
    queue.push_back((start, 0));

    while let Some((node, depth)) = queue.pop_front() {
        if depth >= max_hops {
            continue;
        }
        if let Some(neighbors) = adj.get(node) {
            for &next in neighbors {
                if visited.insert(next) {
                    result.insert(next.to_string());
                    queue.push_back((next, depth + 1));
                }
            }
        }
    }

    result.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ImportRecord, Span, SymbolKind, SymbolNode, SymbolRef, Visibility};

    fn make_file(id: &str, lang: Language, imports: Vec<(&str, Option<&str>, Option<&str>)>) -> FileNode {
        FileNode {
            id: id.to_string(),
            rel_path: id.to_string(),
            abs_path: format!("/repo/{id}"),
            language: lang,
            size_bytes: 100,
            line_count: 10,
            imports: imports
                .into_iter()
                .map(|(spec, resolved, ext)| ImportRecord {
                    raw_specifier: spec.to_string(),
                    resolved_file_id: resolved.map(str::to_string),
                    external_package: ext.map(str::to_string),
                    imported_names: vec![],
                    is_type_only: false,
                    is_dynamic: false,
                    line: 1,
                })
                .collect(),
            exports: vec![],
            symbols: vec![],
            business_rules: vec![],
        }
    }

    #[test]
    fn builds_graph_metrics_cycles_hubs_entry_points_and_orphans() {
        // entry.ts -> a.ts -> b.ts -> a.ts (cycle between a and b)
        // entry.ts -> hub.ts
        // a.ts -> hub.ts
        // b.ts -> hub.ts
        // orphan.ts (no edges)
        let files = vec![
            make_file(
                "entry.ts",
                Language::TypeScript,
                vec![
                    ("./a", Some("a.ts"), None),
                    ("./hub", Some("hub.ts"), None),
                    ("react", None, Some("react")),
                ],
            ),
            make_file(
                "a.ts",
                Language::TypeScript,
                vec![("./b", Some("b.ts"), None), ("./hub", Some("hub.ts"), None)],
            ),
            make_file(
                "b.ts",
                Language::TypeScript,
                vec![("./a", Some("a.ts"), None), ("./hub", Some("hub.ts"), None)],
            ),
            make_file("hub.ts", Language::TypeScript, vec![]),
            make_file("orphan.ts", Language::TypeScript, vec![]),
        ];

        let map = build_project_map("/repo", files, vec![]);

        assert_eq!(map.metrics.total_files, 5);
        assert_eq!(map.metrics.total_edges, 6);
        assert_eq!(map.external_deps, vec!["react"]);
        assert_eq!(map.metrics.cycles, vec![vec!["a.ts", "b.ts"]]);
        assert_eq!(map.metrics.entry_points, vec!["entry.ts"]);
        assert_eq!(map.metrics.orphan_files, vec!["orphan.ts"]);

        // hub.ts has in_degree = 3, should be first
        assert_eq!(map.metrics.top_hubs[0].file_id, "hub.ts");
        assert_eq!(map.metrics.top_hubs[0].in_degree, 3);
        assert_eq!(map.metrics.top_hubs[0].out_degree, 0);
    }

    #[test]
    fn computes_impact_analysis_hops_and_callers_callees() {
        // app.ts -> service.ts -> repo.ts -> db.ts
        let mut app = make_file("app.ts", Language::TypeScript, vec![("./service", Some("service.ts"), None)]);
        app.symbols.push(SymbolNode {
            id: "app.ts::main".to_string(),
            name: "main".to_string(),
            kind: SymbolKind::Function,
            visibility: Visibility::Public,
            signature: "function main()".to_string(),
            span: Span { start_line: 1, end_line: 5 },
            references: vec![SymbolRef {
                target_name: "fetchUser".to_string(),
                target_file_id: Some("service.ts".to_string()),
                target_symbol_id: Some("service.ts::fetchUser".to_string()),
                line: 3,
                is_call: true,
            }],
        });

        let mut service = make_file("service.ts", Language::TypeScript, vec![("./repo", Some("repo.ts"), None)]);
        service.symbols.push(SymbolNode {
            id: "service.ts::fetchUser".to_string(),
            name: "fetchUser".to_string(),
            kind: SymbolKind::Function,
            visibility: Visibility::Public,
            signature: "function fetchUser()".to_string(),
            span: Span { start_line: 1, end_line: 5 },
            references: vec![SymbolRef {
                target_name: "query".to_string(),
                target_file_id: Some("repo.ts".to_string()),
                target_symbol_id: Some("repo.ts::query".to_string()),
                line: 2,
                is_call: true,
            }],
        });

        let repo = make_file("repo.ts", Language::TypeScript, vec![("./db", Some("db.ts"), None)]);
        let db = make_file("db.ts", Language::TypeScript, vec![]);

        let map = build_project_map("/repo", vec![app, service, repo, db], vec![]);

        // 1-hop around service.ts
        let impact_1 = impact_analysis(&map, "service.ts", 1);
        assert_eq!(impact_1.upstream, vec!["repo.ts"]);
        assert_eq!(impact_1.downstream, vec!["app.ts"]);
        assert_eq!(impact_1.callers.len(), 1);
        assert_eq!(impact_1.callers[0].from_symbol_id, "app.ts::main");
        assert_eq!(impact_1.callees.len(), 1);
        assert_eq!(impact_1.callees[0].to_symbol_id, "repo.ts::query");

        // 2-hop around service.ts reaches db.ts upstream
        let impact_2 = impact_analysis(&map, "service.ts", 2);
        assert_eq!(impact_2.upstream, vec!["db.ts", "repo.ts"]);
        assert_eq!(impact_2.downstream, vec!["app.ts"]);
    }
}
