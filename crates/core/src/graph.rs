use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::model::{EdgeKind, EdgeTarget, Occurrence, ScanReport};
use crate::tree::build_stable_path_id;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphRelationKind {
    Normal,
    Cycle,
    Shared,
    Optional,
    UnknownOrigin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphNode {
    pub id: String,
    pub label: String,
    pub canonical_name: String,
    pub version: String,
    pub workspace: String,
    pub is_target: bool,
    pub is_root: bool,
    pub is_direct_parent: bool,
    pub is_shared: bool,
    pub is_optional: bool,
    pub is_unknown_origin: bool,
    pub rank: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphEdge {
    pub from: String,
    pub to: String,
    pub kind: GraphRelationKind,
    pub requested_name: String,
    pub requested_range: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhyInstalledPath {
    pub path_id: String,
    pub occurrence_ids: Vec<String>,
    pub labels: Vec<String>,
    pub direct_parent: Option<String>,
    pub length: usize,
    pub is_shortest: bool,
    pub has_cycle: bool,
    pub has_optional: bool,
    pub unknown_origin: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhyInstalledGraph {
    pub target_occurrence_id: String,
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub paths: Vec<WhyInstalledPath>,
    pub nearest_direct_parents: Vec<String>,
    pub total_paths_found: usize,
    pub returned_paths: usize,
    pub omitted_paths: usize,
    pub truncated_nodes: usize,
    pub notice: Option<String>,
}

/// Builds a bounded reverse-edge dependency graph explaining why `selected_occurrence_id` is installed.
/// Shortest supporting paths appear first, and `path_id` values match `build_dependency_tree`.
pub fn build_why_installed_graph(
    report: &ScanReport,
    selected_occurrence_id: &str,
    max_paths: usize,
    max_nodes: usize,
) -> WhyInstalledGraph {
    let occ_by_id: BTreeMap<&str, &Occurrence> = report
        .occurrences
        .iter()
        .map(|o| (o.id.as_str(), o))
        .collect();

    let mut incoming: BTreeMap<&str, Vec<&crate::model::DependencyEdge>> = BTreeMap::new();
    let mut in_degree: BTreeMap<&str, usize> = BTreeMap::new();

    for edge in &report.edges {
        if let EdgeTarget::Occurrence { id } = &edge.target {
            if occ_by_id.contains_key(id.as_str()) && occ_by_id.contains_key(edge.parent_id.as_str()) {
                incoming.entry(id.as_str()).or_default().push(edge);
                *in_degree.entry(id.as_str()).or_insert(0) += 1;
            }
        }
    }
    for list in incoming.values_mut() {
        list.sort_by(|a, b| a.parent_id.cmp(&b.parent_id).then_with(|| a.requested_name.cmp(&b.requested_name)));
    }

    let Some(target_occ) = occ_by_id.get(selected_occurrence_id).copied() else {
        return WhyInstalledGraph {
            target_occurrence_id: selected_occurrence_id.to_string(),
            nodes: vec![],
            edges: vec![],
            paths: vec![],
            nearest_direct_parents: vec![],
            total_paths_found: 0,
            returned_paths: 0,
            omitted_paths: 0,
            truncated_nodes: 0,
            notice: Some("Selected occurrence was not found in this snapshot.".to_string()),
        };
    };

    // BFS backward from target to discover shortest-first paths back to roots/cycles/unknown origins.
    struct ReverseState<'a> {
        chain: Vec<&'a str>, // leaf -> ... -> current
        has_cycle: bool,
        has_optional: bool,
        seg_edges: Vec<Option<&'a crate::model::DependencyEdge>>, // aligned with chain transitions
    }

    let mut all_paths: Vec<WhyInstalledPath> = Vec::new();
    let mut queue: VecDeque<ReverseState<'_>> = VecDeque::new();
    queue.push_back(ReverseState {
        chain: vec![target_occ.id.as_str()],
        has_cycle: false,
        has_optional: target_occ.is_optional,
        seg_edges: vec![],
    });

    let hard_discovery_cap = max_paths.max(1).saturating_mul(20).max(100);
    let mut visited_expansions = 0usize;

    while let Some(state) = queue.pop_front() {
        visited_expansions += 1;
        if visited_expansions > 2000 || all_paths.len() >= hard_discovery_cap {
            break;
        }
        let current = *state.chain.last().unwrap();
        let parents = incoming.get(current);

        let is_root = parents.map(|v| v.is_empty()).unwrap_or(true);
        let importer = occ_by_id.get(current).is_some_and(|o| o.relative_locator.is_empty());
        if importer || is_root || state.has_cycle || state.chain.len() >= 16 {
            let mut forward_ids: Vec<String> = state.chain.iter().rev().map(|s| (*s).to_string()).collect();
            let mut labels = Vec::with_capacity(forward_ids.len());
            let mut segments = Vec::with_capacity(forward_ids.len());
            let mut forward_edges: Vec<Option<&crate::model::DependencyEdge>> = state.seg_edges.iter().rev().copied().collect();
            forward_edges.insert(0, None);

            for (idx, oid) in forward_ids.iter().enumerate() {
                let occ = occ_by_id.get(oid.as_str()).copied().unwrap();
                let ver = occ.version.exact_value().unwrap_or("unresolved");
                labels.push(format!("{}@{}", occ.original_name, ver));
                if idx > 0 {
                    if let Some(edge) = forward_edges[idx] {
                        if occ.original_name != occ.canonical_name || edge.requested_name != occ.canonical_name {
                            segments.push(format!("{}({})@{ver}", edge.requested_name, occ.canonical_name));
                        } else {
                            segments.push(format!("{}@{ver}", occ.canonical_name));
                        }
                    } else {
                        segments.push(format!("{}@{ver}", occ.canonical_name));
                    }
                } else {
                    segments.push(format!("{}@{ver}", occ.canonical_name));
                }
            }

            let root_occ = occ_by_id.get(forward_ids[0].as_str()).copied().unwrap();
            let unknown_origin = state.chain.len() == 1 && !root_occ.relative_locator.is_empty() && is_root;
            let direct_parent = if forward_ids.len() >= 2 {
                occ_by_id
                    .get(forward_ids[1].as_str())
                    .map(|o| o.canonical_name.clone())
            } else {
                None
            };
            let path_id = build_stable_path_id(&target_occ.workspace, &segments);
            let length = forward_ids.len().saturating_sub(1);
            if !all_paths.iter().any(|p| p.path_id == path_id && p.occurrence_ids == forward_ids) {
                all_paths.push(WhyInstalledPath {
                    path_id,
                    occurrence_ids: std::mem::take(&mut forward_ids),
                    labels,
                    direct_parent,
                    length,
                    is_shortest: false,
                    has_cycle: state.has_cycle,
                    has_optional: state.has_optional,
                    unknown_origin,
                });
            }
            if is_root || state.has_cycle || state.chain.len() >= 16 {
                continue;
            }
        }

        for edge in parents.unwrap() {
            let parent_id = edge.parent_id.as_str();
            let cycle = state.chain.contains(&parent_id);
            let mut next_chain = state.chain.clone();
            next_chain.push(parent_id);
            let mut next_edges = state.seg_edges.clone();
            next_edges.push(Some(*edge));
            queue.push_back(ReverseState {
                chain: next_chain,
                has_cycle: cycle,
                has_optional: state.has_optional || edge.kind == EdgeKind::Optional,
                seg_edges: next_edges,
            });
        }
    }

    // Order shortest path first, then deterministic path_id.
    all_paths.sort_by(|a, b| a.length.cmp(&b.length).then_with(|| a.path_id.cmp(&b.path_id)));
    if let Some(first) = all_paths.first() {
        let shortest_len = first.length;
        for p in &mut all_paths {
            p.is_shortest = p.length == shortest_len;
        }
    }

    let total_paths_found = all_paths.len();
    let kept_paths: Vec<WhyInstalledPath> = all_paths.into_iter().take(max_paths.max(1)).collect();
    let returned_paths = kept_paths.len();
    let omitted_paths = total_paths_found.saturating_sub(returned_paths);

    // Collect distinct nodes and edges across kept paths, bounded by `max_nodes`.
    let mut node_ids: BTreeSet<String> = BTreeSet::new();
    let mut rank_by_id: BTreeMap<String, usize> = BTreeMap::new();
    let mut nearest_parents_set: BTreeSet<String> = BTreeSet::new();

    for p in &kept_paths {
        if let Some(dp) = &p.direct_parent {
            nearest_parents_set.insert(dp.clone());
        }
        for (idx, oid) in p.occurrence_ids.iter().enumerate() {
            node_ids.insert(oid.clone());
            rank_by_id
                .entry(oid.clone())
                .and_modify(|r| *r = (*r).min(idx))
                .or_insert(idx);
        }
    }

    let total_distinct_nodes = node_ids.len();
    let node_cap = max_nodes.max(1);
    let kept_node_ids: BTreeSet<String> = node_ids.into_iter().take(node_cap).collect();
    let truncated_nodes = total_distinct_nodes.saturating_sub(kept_node_ids.len());

    let mut nodes: Vec<GraphNode> = Vec::new();
    for oid in &kept_node_ids {
        if let Some(occ) = occ_by_id.get(oid.as_str()).copied() {
            let deg = in_degree.get(oid.as_str()).copied().unwrap_or(0);
            let is_root = occ.relative_locator.is_empty();
            let is_unknown_origin = deg == 0 && !occ.relative_locator.is_empty();
            nodes.push(GraphNode {
                id: occ.id.clone(),
                label: format!("{}@{}", occ.original_name, occ.version.exact_value().unwrap_or("unresolved")),
                canonical_name: occ.canonical_name.clone(),
                version: occ.version.exact_value().unwrap_or("unresolved").to_string(),
                workspace: occ.workspace.clone(),
                is_target: occ.id == selected_occurrence_id,
                is_root,
                is_direct_parent: nearest_parents_set.contains(&occ.canonical_name),
                is_shared: deg > 1,
                is_optional: occ.is_optional,
                is_unknown_origin,
                rank: rank_by_id.get(oid).copied().unwrap_or(0),
            });
        }
    }
    nodes.sort_by(|a, b| a.rank.cmp(&b.rank).then_with(|| a.label.cmp(&b.label)));

    let mut edge_seen: BTreeSet<(String, String)> = BTreeSet::new();
    let mut edges: Vec<GraphEdge> = Vec::new();
    for e in &report.edges {
        if let EdgeTarget::Occurrence { id } = &e.target {
            if kept_node_ids.contains(&e.parent_id)
                && kept_node_ids.contains(id)
                && edge_seen.insert((e.parent_id.clone(), id.clone()))
            {
                let target_shared = in_degree.get(id.as_str()).copied().unwrap_or(0) > 1;
                let parent_rank = rank_by_id.get(&e.parent_id).copied().unwrap_or(0);
                let child_rank = rank_by_id.get(id).copied().unwrap_or(0);
                let kind = if child_rank <= parent_rank {
                    GraphRelationKind::Cycle
                } else if e.kind == EdgeKind::Optional {
                    GraphRelationKind::Optional
                } else if target_shared {
                    GraphRelationKind::Shared
                } else {
                    GraphRelationKind::Normal
                };
                edges.push(GraphEdge {
                    from: e.parent_id.clone(),
                    to: id.clone(),
                    kind,
                    requested_name: e.requested_name.clone(),
                    requested_range: e.requested_range.clone(),
                });
            }
        }
    }

    let notice = if omitted_paths > 0 || truncated_nodes > 0 {
        Some(format!(
            "Showing {returned_paths} of {total_paths_found} path(s) ({omitted_paths} omitted, {truncated_nodes} node(s) bounded)."
        ))
    } else if kept_paths.iter().any(|p| p.unknown_origin) {
        Some("Origin could not be traced back to the root manifest (disconnected occurrence).".to_string())
    } else {
        None
    };

    WhyInstalledGraph {
        target_occurrence_id: selected_occurrence_id.to_string(),
        nodes,
        edges,
        paths: kept_paths,
        nearest_direct_parents: nearest_parents_set.into_iter().collect(),
        total_paths_found,
        returned_paths,
        omitted_paths,
        truncated_nodes,
        notice,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        DependencyEdge, EdgeConfidence, ResolvedVersion, ScanCounts, ScanMetadata, ScanMode,
        SourceClassification,
    };
    use crate::protocol::RelativeSourceLocation;
    use crate::tree::build_dependency_tree;

    fn mk_occ(id: &str, name: &str, ver: &str, loc: &str) -> Occurrence {
        Occurrence {
            id: id.to_string(),
            relative_locator: loc.to_string(),
            workspace: ".".to_string(),
            ecosystem: "npm".to_string(),
            original_name: name.to_string(),
            canonical_name: name.to_string(),
            version: ResolvedVersion::Exact {
                value: ver.to_string(),
            },
            source_classification: SourceClassification::PublicRegistry,
            target_platform: None,
            observation: None,
            is_dev: false,
            is_optional: false,
        }
    }

    fn mk_edge(p: &str, c: &str, req: &str, kind: EdgeKind) -> DependencyEdge {
        DependencyEdge {
            parent_id: p.to_string(),
            target: EdgeTarget::Occurrence { id: c.to_string() },
            requested_name: req.to_string(),
            requested_range: "*".to_string(),
            kind,
            source_location: RelativeSourceLocation {
                file: "package-lock.json".to_string(),
                line: Some(1),
                column: None,
                locator: None,
            },
            confidence: EdgeConfidence::Exact,
        }
    }

    #[test]
    fn matches_tree_path_ids_for_nested_shared_cyclic_and_disconnected_packages() {
        let report = ScanReport {
            scan: ScanMetadata {
                project_key: "p".to_string(),
                project_name: "p".to_string(),
                scope_description: "npm".to_string(),
                lockfile_hashes: Default::default(),
                parser_version: "test".to_string(),
                started_at: "2026-12-19T00:00:00Z".to_string(),
                ended_at: "2026-12-19T00:00:00Z".to_string(),
                mode: ScanMode::LocalOnly,
                is_sample: false,
                canceled: false,
            },
            counts: ScanCounts {
                advisory_groups: None,
                distinct_affected_versions: None,
                physical_occurrences: 5,
                logical_routes: 5,
                affected_occurrences: 0,
                affected_routes: 0,
                unknown_routes: 0,
                path_count_is_lower_bound: false,
            },
            occurrences: vec![
                mk_occ("root", "app", "1.0.0", ""),
                mk_occ("a", "parent-a", "1.0.0", "node_modules/parent-a"),
                mk_occ("b", "parent-b", "1.0.0", "node_modules/parent-b"),
                mk_occ("target", "lodash", "4.17.20", "node_modules/lodash"),
                mk_occ("orphan", "disconnected-pkg", "0.1.0", "node_modules/disconnected-pkg"),
            ],
            edges: vec![
                mk_edge("root", "a", "parent-a", EdgeKind::Runtime),
                mk_edge("root", "b", "parent-b", EdgeKind::Optional),
                mk_edge("root", "target", "lodash", EdgeKind::Runtime), // direct shortest path!
                mk_edge("a", "target", "lodash", EdgeKind::Runtime),
                mk_edge("b", "target", "lodash", EdgeKind::Optional),
                mk_edge("target", "a", "parent-a", EdgeKind::Runtime), // cycle!
            ],
            advisories: vec![],
            findings: vec![],
        };

        let tree = build_dependency_tree(&report, 100);
        let tree_path_ids: BTreeSet<&str> = tree.nodes.iter().map(|n| n.path_id.as_str()).collect();

        // Short list limit of 2 must explicitly report omitted paths (no silent truncation).
        let bounded = build_why_installed_graph(&report, "target", 2, 20);
        assert_eq!(bounded.paths[0].length, 1);
        assert!(bounded.paths[0].is_shortest);
        assert_eq!(bounded.returned_paths, 2);
        assert!(bounded.omitted_paths >= 1);
        assert!(bounded.notice.as_deref().unwrap().contains("omitted"));
        for p in &bounded.paths {
            if !p.has_cycle {
                assert!(
                    tree_path_ids.contains(p.path_id.as_str()),
                    "missing path_id {} in tree",
                    p.path_id
                );
            }
        }

        // Disconnected package reports unknown origin explicitly.
        let orphan_graph = build_why_installed_graph(&report, "orphan", 5, 10);
        assert_eq!(orphan_graph.paths.len(), 1);
        assert!(orphan_graph.paths[0].unknown_origin);
        assert!(orphan_graph.nodes[0].is_unknown_origin);
    }
}
