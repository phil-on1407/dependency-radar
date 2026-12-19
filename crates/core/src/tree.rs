use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::model::{EdgeKind, EdgeTarget, EvidenceState, Occurrence, ScanReport};

/// Flattened, lazily expandable dependency tree node with a stable path identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeNodeView {
    pub path_id: String,
    pub occurrence_id: String,
    pub parent_path_id: Option<String>,
    pub workspace: String,
    pub package_name: String,
    pub canonical_name: String,
    pub version: String,
    pub alias: Option<String>,
    pub depth: usize,
    pub direct_or_transitive: String,
    pub scope: String,
    pub status: String,
    pub advisory_ids: Vec<String>,
    pub child_count: usize,
    pub source_locator: Option<String>,
    pub source_line_span: Option<(u32, u32)>,
    pub is_cycle: bool,
    pub is_shared: bool,
    pub is_optional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoundedTreeSlice {
    pub nodes: Vec<TreeNodeView>,
    pub total_count: usize,
    pub returned_count: usize,
    pub truncated: bool,
    pub lower_bound_note: Option<String>,
}

/// Stable deterministic path ID shared between the dependency tree explorer and Why Installed graph.
pub fn build_stable_path_id(workspace: &str, segments: &[String]) -> String {
    let ws = if workspace.is_empty() { "." } else { workspace };
    if segments.is_empty() {
        format!("path:{ws}:root")
    } else {
        format!("path:{ws}:{}", segments.join(">"))
    }
}

fn scope_label(is_dev: bool, edge_kind: Option<EdgeKind>) -> String {
    if is_dev || matches!(edge_kind, Some(EdgeKind::Dev | EdgeKind::Build)) {
        "Dev / CI".to_string()
    } else if matches!(edge_kind, Some(EdgeKind::Optional)) {
        "Optional".to_string()
    } else {
        "Runtime".to_string()
    }
}

/// Builds a bounded, cycle-safe dependency tree with stable path IDs preserving physical copies and shared nodes.
pub fn build_dependency_tree(report: &ScanReport, max_nodes: usize) -> BoundedTreeSlice {
    let occ_by_id: BTreeMap<&str, &Occurrence> = report
        .occurrences
        .iter()
        .map(|o| (o.id.as_str(), o))
        .collect();

    let mut children_by_parent: BTreeMap<&str, Vec<&crate::model::DependencyEdge>> = BTreeMap::new();
    let mut in_degree: BTreeMap<&str, usize> = BTreeMap::new();

    for edge in &report.edges {
        if let EdgeTarget::Occurrence { id } = &edge.target {
            if occ_by_id.contains_key(id.as_str()) {
                children_by_parent
                    .entry(edge.parent_id.as_str())
                    .or_default()
                    .push(edge);
                *in_degree.entry(id.as_str()).or_insert(0) += 1;
            }
        }
    }

    // Sort children deterministically by requested name, then occurrence ID.
    for list in children_by_parent.values_mut() {
        list.sort_by(|a, b| {
            let a_id = match &a.target {
                EdgeTarget::Occurrence { id } => id.as_str(),
                EdgeTarget::Unresolved { .. } => "",
            };
            let b_id = match &b.target {
                EdgeTarget::Occurrence { id } => id.as_str(),
                EdgeTarget::Unresolved { .. } => "",
            };
            a.requested_name.cmp(&b.requested_name).then_with(|| a_id.cmp(b_id))
        });
    }

    // Map occurrence_id -> (status, advisory_ids) from findings.
    let mut status_by_occ: BTreeMap<&str, (&str, BTreeSet<String>)> = BTreeMap::new();
    for finding in &report.findings {
        let label = match finding.evidence_state {
            EvidenceState::Affected => "affected",
            EvidenceState::Unverified => "unverified",
            EvidenceState::CleanVerified => "patched",
            EvidenceState::NotRequested | EvidenceState::Unknown => "unknown",
        };
        for oid in &finding.affected_occurrence_ids {
            let entry = status_by_occ
                .entry(oid.as_str())
                .or_insert_with(|| (label, BTreeSet::new()));
            if label == "affected" {
                entry.0 = "affected";
            } else if entry.0 != "affected" && label == "unverified" {
                entry.0 = "unverified";
            }
            entry.1.insert(finding.advisory_id.clone());
            for alias in &finding.aliases {
                entry.1.insert(alias.clone());
            }
        }
        for path in &finding.unknown_paths {
            if let Some(leaf) = path.occurrence_ids.last() {
                let entry = status_by_occ
                    .entry(leaf.as_str())
                    .or_insert_with(|| ("unverified", BTreeSet::new()));
                if entry.0 != "affected" {
                    entry.0 = "unverified";
                }
                if !finding.advisory_id.is_empty() {
                    entry.1.insert(finding.advisory_id.clone());
                }
            }
        }
    }

    // Identify root occurrences (no incoming edges from another occurrence).
    let mut roots: Vec<&Occurrence> = report
        .occurrences
        .iter()
        .filter(|o| o.relative_locator.is_empty() || in_degree.get(o.id.as_str()).copied().unwrap_or(0) == 0)
        .collect();
    roots.sort_by(|a, b| a.workspace.cmp(&b.workspace).then_with(|| a.id.cmp(&b.id)));

    if roots.is_empty() && !report.occurrences.is_empty() {
        roots.push(&report.occurrences[0]);
    }

    let mut nodes: Vec<TreeNodeView> = Vec::new();
    let mut total_count = 0usize;
    let mut truncated = false;
    let cap = max_nodes.max(1);

    struct Frame<'a> {
        occ: &'a Occurrence,
        parent_path_id: Option<String>,
        segments: Vec<String>,
        depth: usize,
        edge_kind: Option<EdgeKind>,
        alias: Option<String>,
        source_locator: Option<String>,
        source_line_span: Option<(u32, u32)>,
        ancestors: BTreeSet<&'a str>,
        is_cycle: bool,
    }

    let mut stack: Vec<Frame<'_>> = Vec::new();
    for root in roots.into_iter().rev() {
        let mut ancestors = BTreeSet::new();
        ancestors.insert(root.id.as_str());
        let seg = format!("{}@{}", root.canonical_name, root.version.exact_value().unwrap_or("unresolved"));
        stack.push(Frame {
            occ: root,
            parent_path_id: None,
            segments: vec![seg],
            depth: 0,
            edge_kind: None,
            alias: None,
            source_locator: None,
            source_line_span: None,
            ancestors,
            is_cycle: false,
        });
    }

    while let Some(frame) = stack.pop() {
        total_count += 1;
        if nodes.len() >= cap {
            truncated = true;
            continue;
        }

        let occ = frame.occ;
        let path_id = build_stable_path_id(&occ.workspace, &frame.segments);
        let child_edges = if frame.is_cycle {
            None
        } else {
            children_by_parent.get(occ.id.as_str())
        };
        let child_count = child_edges.map(|v| v.len()).unwrap_or(0);
        let (status, advisories) = status_by_occ
            .get(occ.id.as_str())
            .map(|(s, a)| ((*s).to_string(), a.iter().cloned().collect()))
            .unwrap_or_else(|| ("none".to_string(), vec![]));
        let is_shared = in_degree.get(occ.id.as_str()).copied().unwrap_or(0) > 1;
        let direct_or_transitive = if frame.depth == 0 {
            "root"
        } else if frame.depth == 1 {
            "direct"
        } else {
            "transitive"
        };

        nodes.push(TreeNodeView {
            path_id: path_id.clone(),
            occurrence_id: occ.id.clone(),
            parent_path_id: frame.parent_path_id,
            workspace: occ.workspace.clone(),
            package_name: occ.original_name.clone(),
            canonical_name: occ.canonical_name.clone(),
            version: occ.version.exact_value().unwrap_or("unresolved").to_string(),
            alias: frame.alias,
            depth: frame.depth,
            direct_or_transitive: direct_or_transitive.to_string(),
            scope: scope_label(occ.is_dev, frame.edge_kind),
            status,
            advisory_ids: advisories,
            child_count,
            source_locator: frame.source_locator,
            source_line_span: frame.source_line_span,
            is_cycle: frame.is_cycle,
            is_shared,
            is_optional: occ.is_optional || matches!(frame.edge_kind, Some(EdgeKind::Optional)),
        });

        if let Some(edges) = child_edges {
            // Track sibling duplicates so two physical copies under the same parent stay distinct.
            for edge in edges.iter().rev() {
                let EdgeTarget::Occurrence { id } = &edge.target else {
                    continue;
                };
                let Some(child_occ) = occ_by_id.get(id.as_str()).copied() else {
                    continue;
                };
                let is_cycle = frame.ancestors.contains(child_occ.id.as_str());
                let mut next_segments = frame.segments.clone();
                let seg = if child_occ.original_name != child_occ.canonical_name
                    || edge.requested_name != child_occ.canonical_name
                {
                    format!(
                        "{}({})@{}",
                        edge.requested_name,
                        child_occ.canonical_name,
                        child_occ.version.exact_value().unwrap_or("unresolved")
                    )
                } else {
                    format!(
                        "{}@{}",
                        child_occ.canonical_name,
                        child_occ.version.exact_value().unwrap_or("unresolved")
                    )
                };
                next_segments.push(seg);

                let mut next_ancestors = frame.ancestors.clone();
                next_ancestors.insert(child_occ.id.as_str());

                let alias = if edge.requested_name != child_occ.canonical_name {
                    Some(edge.requested_name.clone())
                } else {
                    None
                };

                let span = edge.source_location.line.map(|l| (l, l));

                stack.push(Frame {
                    occ: child_occ,
                    parent_path_id: Some(path_id.clone()),
                    segments: next_segments,
                    depth: frame.depth + 1,
                    edge_kind: frame.edge_kind.filter(|k| matches!(k, EdgeKind::Dev | EdgeKind::Optional)).or(Some(edge.kind)),
                    alias,
                    source_locator: Some(edge.source_location.file.clone()),
                    source_line_span: span,
                    ancestors: next_ancestors,
                    is_cycle,
                });
            }
        }
    }

    let returned_count = nodes.len();
    let lower_bound_note = if truncated {
        Some(format!(
            "Showing first {returned_count} of at least {total_count} tree path nodes (bounded view)."
        ))
    } else {
        None
    };

    BoundedTreeSlice {
        nodes,
        total_count,
        returned_count,
        truncated,
        lower_bound_note,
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

    fn occ(id: &str, name: &str, version: &str, is_dev: bool) -> Occurrence {
        Occurrence {
            id: id.to_string(),
            relative_locator: format!("node_modules/{name}"),
            workspace: ".".to_string(),
            ecosystem: "npm".to_string(),
            original_name: name.to_string(),
            canonical_name: name.to_string(),
            version: ResolvedVersion::Exact {
                value: version.to_string(),
            },
            source_classification: SourceClassification::PublicRegistry,
            target_platform: None,
            observation: None,
            is_dev,
            is_optional: false,
        }
    }

    fn edge(parent: &str, child: &str, req: &str, kind: EdgeKind) -> DependencyEdge {
        DependencyEdge {
            parent_id: parent.to_string(),
            target: EdgeTarget::Occurrence {
                id: child.to_string(),
            },
            requested_name: req.to_string(),
            requested_range: "*".to_string(),
            kind,
            source_location: RelativeSourceLocation {
                file: "package-lock.json".to_string(),
                line: Some(12),
                column: None,
                locator: None,
            },
            confidence: EdgeConfidence::Exact,
        }
    }

    #[test]
    fn builds_bounded_tree_with_long_scoped_names_two_copies_shared_node_and_cycle() {
        let mut occurrences = vec![
            occ("root", "monorepo-root", "1.0.0", false),
            occ("a", "@very-long-scope/service-alpha-connector", "1.0.0", false),
            occ("b", "@very-long-scope/build-helper-beta", "2.0.0", true),
            occ("shared", "shared-util", "3.0.0", false),
            occ("copy_old", "lodash", "4.17.20", true),
            occ("copy_new", "lodash", "4.17.21", false),
        ];
        let mut edges = vec![
            edge("root", "a", "@very-long-scope/service-alpha-connector", EdgeKind::Runtime),
            edge("root", "b", "@very-long-scope/build-helper-beta", EdgeKind::Dev),
            edge("a", "shared", "shared-util", EdgeKind::Runtime),
            edge("b", "shared", "shared-util", EdgeKind::Dev),
            edge("a", "copy_new", "lodash", EdgeKind::Runtime),
            edge("b", "copy_old", "lodash", EdgeKind::Dev),
            // Cycle: shared -> a
            edge("shared", "a", "@very-long-scope/service-alpha-connector", EdgeKind::Runtime),
        ];

        // Add 1,500 synthetic children to verify bounded slicing & lower bound.
        for i in 0..1500 {
            let id = format!("syn_{i}");
            occurrences.push(occ(&id, &format!("@org/synthetic-pkg-{i}"), "1.0.0", false));
            edges.push(edge("root", &id, &format!("@org/synthetic-pkg-{i}"), EdgeKind::Runtime));
        }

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
                physical_occurrences: occurrences.len() as u64,
                logical_routes: edges.len() as u64,
                affected_occurrences: 0,
                affected_routes: 0,
                unknown_routes: 0,
                path_count_is_lower_bound: false,
            },
            occurrences,
            edges,
            advisories: vec![],
            findings: vec![],
        };

        let slice = build_dependency_tree(&report, 200);
        assert!(slice.truncated);
        assert_eq!(slice.returned_count, 200);
        assert!(slice.total_count > 1500);
        assert!(slice.lower_bound_note.as_deref().unwrap().contains("bounded view"));

        // Verify full slice detects shared node, two lodash copies, and cycle termination.
        let full = build_dependency_tree(&report, 5000);
        assert!(full.nodes.iter().any(|n| n.occurrence_id == "shared" && n.is_shared));
        assert!(full.nodes.iter().any(|n| n.is_cycle));
        let lodash_versions: BTreeSet<&str> = full
            .nodes
            .iter()
            .filter(|n| n.canonical_name == "lodash")
            .map(|n| n.version.as_str())
            .collect();
        assert_eq!(lodash_versions, BTreeSet::from(["4.17.20", "4.17.21"]));
    }
}
