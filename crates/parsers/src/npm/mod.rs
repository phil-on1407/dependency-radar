use std::collections::{BTreeMap, BTreeSet};

use philon_radar_core::{
    stable_id, validate_relative_path, DependencyEdge, DependencyPath, DiagnosticIssue,
    DiagnosticLevel, EdgeConfidence, EdgeKind, EdgeTarget, Occurrence, RelativeSourceLocation,
    ResolvedVersion, SourceClassification,
};
use serde::Deserialize;

pub const NPM_V3_PARSER_VERSION: &str = "npm-v3/0.1.0";
pub const DEFAULT_MAX_PATHS_PER_TARGET: usize = 64;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawManifest {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    version: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawLockPackage {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    resolved: Option<String>,
    #[serde(default)]
    dev: bool,
    #[serde(default)]
    optional: bool,
    #[serde(default)]
    dependencies: BTreeMap<String, String>,
    #[serde(default)]
    dev_dependencies: BTreeMap<String, String>,
    #[serde(default)]
    optional_dependencies: BTreeMap<String, String>,
    #[serde(default)]
    peer_dependencies: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawLockfile {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    lockfile_version: Option<u32>,
    #[serde(default)]
    packages: Option<BTreeMap<String, RawLockPackage>>,
}

/// Output of parsing a lockfile purely as data without executing any project code.
#[derive(Debug, Clone)]
pub struct ParsedInventory {
    pub project_name: String,
    pub parser_version: String,
    pub root_id: Option<String>,
    pub occurrences: Vec<Occurrence>,
    pub edges: Vec<DependencyEdge>,
    pub reverse_edges: BTreeMap<String, Vec<String>>,
    pub issues: Vec<DiagnosticIssue>,
}

impl ParsedInventory {
    /// Returns all unique occurrence IDs reachable from the root via cycle-safe DFS.
    pub fn occurrence_by_id(&self, id: &str) -> Option<&Occurrence> {
        self.occurrences.iter().find(|o| o.id == id)
    }

    /// Enumerates root-to-target logical paths with a path-local visited set so cycles terminate.
    /// Returns `(paths, truncated)` where `truncated == true` means `max_paths` capped enumeration.
    pub fn paths_to_occurrence(
        &self,
        target_id: &str,
        max_paths: usize,
    ) -> (Vec<DependencyPath>, bool) {
        let Some(root_id) = &self.root_id else {
            return (vec![], false);
        };
        if target_id == root_id {
            return (vec![], false);
        }

        let occ_map: BTreeMap<&str, &Occurrence> = self
            .occurrences
            .iter()
            .map(|o| (o.id.as_str(), o))
            .collect();

        let mut adj: BTreeMap<&str, Vec<&DependencyEdge>> = BTreeMap::new();
        for edge in &self.edges {
            adj.entry(edge.parent_id.as_str()).or_default().push(edge);
        }

        let mut paths = Vec::new();
        let mut truncated = false;
        let mut visited: BTreeSet<&str> = BTreeSet::new();
        let mut step_ids: Vec<&str> = vec![root_id.as_str()];
        let mut step_names: Vec<String> = vec![occ_map
            .get(root_id.as_str())
            .map(|o| o.canonical_name.clone())
            .unwrap_or_else(|| "root".to_string())];
        visited.insert(root_id.as_str());

        fn dfs<'a>(
            current: &'a str,
            target: &'a str,
            current_scope: Option<EdgeKind>,
            adj: &BTreeMap<&'a str, Vec<&'a DependencyEdge>>,
            occ_map: &BTreeMap<&'a str, &'a Occurrence>,
            visited: &mut BTreeSet<&'a str>,
            step_ids: &mut Vec<&'a str>,
            step_names: &mut Vec<String>,
            paths: &mut Vec<DependencyPath>,
            truncated: &mut bool,
            max_paths: usize,
        ) {
            if *truncated {
                return;
            }
            let Some(edges) = adj.get(current) else {
                return;
            };
            for edge in edges {
                let EdgeTarget::Occurrence { id: next_id } = &edge.target else {
                    continue;
                };
                if visited.contains(next_id.as_str()) {
                    continue;
                }
                let next_scope = match current_scope {
                    None => edge.kind,
                    Some(EdgeKind::Dev) => EdgeKind::Dev,
                    Some(EdgeKind::Optional) if edge.kind == EdgeKind::Runtime => EdgeKind::Optional,
                    Some(prev) => prev,
                };
                let next_name = occ_map
                    .get(next_id.as_str())
                    .map(|o| o.canonical_name.clone())
                    .unwrap_or_else(|| edge.requested_name.clone());

                step_ids.push(next_id.as_str());
                step_names.push(next_name);

                if next_id == target {
                    if paths.len() >= max_paths {
                        *truncated = true;
                        step_names.pop();
                        step_ids.pop();
                        return;
                    }
                    let direct_parent = step_names
                        .get(1)
                        .cloned()
                        .unwrap_or_else(|| edge.requested_name.clone());
                    let route_parts: Vec<&str> = step_ids.to_vec();
                    let route_id = stable_id("rte", &route_parts);
                    paths.push(DependencyPath {
                        route_id,
                        direct_parent,
                        effective_scope: next_scope,
                        steps: step_names.clone(),
                        occurrence_ids: step_ids.iter().map(|s| (*s).to_string()).collect(),
                        truncated: false,
                    });
                } else {
                    visited.insert(next_id.as_str());
                    dfs(
                        next_id.as_str(),
                        target,
                        Some(next_scope),
                        adj,
                        occ_map,
                        visited,
                        step_ids,
                        step_names,
                        paths,
                        truncated,
                        max_paths,
                    );
                    visited.remove(next_id.as_str());
                }

                step_names.pop();
                step_ids.pop();
                if *truncated {
                    return;
                }
            }
        }

        dfs(
            root_id.as_str(),
            target_id,
            None,
            &adj,
            &occ_map,
            &mut visited,
            &mut step_ids,
            &mut step_names,
            &mut paths,
            &mut truncated,
            max_paths,
        );

        paths.sort_by(|a, b| a.steps.cmp(&b.steps).then_with(|| a.route_id.cmp(&b.route_id)));
        (paths, truncated)
    }

    /// Counts distinct logical routes from root to all occurrences (cycle-safe, capped).
    pub fn count_logical_routes(&self, max_total: usize) -> (u64, bool) {
        let mut total: u64 = 0;
        let mut lower_bound = false;
        for occ in &self.occurrences {
            if Some(&occ.id) == self.root_id.as_ref() {
                continue;
            }
            let remaining = max_total.saturating_sub(total as usize);
            if remaining == 0 {
                lower_bound = true;
                break;
            }
            let (paths, trunc) = self.paths_to_occurrence(&occ.id, remaining);
            total += paths.len() as u64;
            if trunc {
                lower_bound = true;
            }
        }
        (total, lower_bound)
    }
}

fn classify_resolved_source(resolved: Option<&str>, is_root: bool) -> SourceClassification {
    if is_root {
        return SourceClassification::LocalPath;
    }
    let Some(url) = resolved.map(str::trim).filter(|s| !s.is_empty()) else {
        return SourceClassification::Unknown;
    };
    if url.starts_with("file:") || url.starts_with("link:") {
        SourceClassification::LocalPath
    } else if url.starts_with("git+")
        || url.starts_with("git://")
        || url.starts_with("github:")
        || url.starts_with("gitlab:")
        || url.starts_with("bitbucket:")
    {
        SourceClassification::Git
    } else if let Some(host_and_rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) {
        let host = host_and_rest.split('/').next().unwrap_or_default();
        if host.eq_ignore_ascii_case("registry.npmjs.org") {
            SourceClassification::PublicRegistry
        } else {
            SourceClassification::PrivateOrInternal
        }
    } else {
        SourceClassification::Unknown
    }
}

fn extract_name_from_locator(locator: &str) -> Option<String> {
    if locator.is_empty() {
        return None;
    }
    let marker = "node_modules/";
    let idx = locator.rfind(marker)?;
    let tail = &locator[idx + marker.len()..];
    if tail.is_empty() {
        None
    } else {
        Some(tail.to_string())
    }
}

/// Resolves a dependency requested from `parent_locator` using npm's nested-before-ancestor rule.
fn resolve_npm_locator(
    packages: &BTreeMap<String, RawLockPackage>,
    parent_locator: &str,
    dep_name: &str,
) -> Option<String> {
    let mut prefix = parent_locator.to_string();
    loop {
        let candidate = if prefix.is_empty() {
            format!("node_modules/{dep_name}")
        } else {
            format!("{prefix}/node_modules/{dep_name}")
        };
        if packages.contains_key(&candidate) {
            return Some(candidate);
        }
        if prefix.is_empty() {
            return None;
        }
        // Step up to the enclosing package locator above the last "node_modules/".
        if let Some(nm_pos) = prefix.rfind("/node_modules/") {
            prefix.truncate(nm_pos);
        } else if prefix.starts_with("node_modules/") {
            prefix.clear();
        } else {
            return None;
        }
    }
}

/// Parses an npm lockfileVersion 3 document together with its root `package.json`.
pub fn parse_npm_v3(
    project_key: &str,
    manifest_json: &str,
    lockfile_json: &str,
    lockfile_rel_path: &str,
) -> ParsedInventory {
    let mut issues = Vec::new();
    let safe_lock_path = match validate_relative_path(lockfile_rel_path) {
        Ok(p) => p,
        Err(err) => {
            issues.push(DiagnosticIssue {
                code: "invalid_lockfile_path".to_string(),
                level: DiagnosticLevel::Error,
                message: err.to_string(),
                location: None,
                retryable: false,
            });
            return ParsedInventory {
                project_name: "unknown".to_string(),
                parser_version: NPM_V3_PARSER_VERSION.to_string(),
                root_id: None,
                occurrences: vec![],
                edges: vec![],
                reverse_edges: BTreeMap::new(),
                issues,
            };
        }
    };

    let manifest: Option<RawManifest> = match serde_json::from_str(manifest_json) {
        Ok(m) => Some(m),
        Err(err) => {
            issues.push(DiagnosticIssue {
                code: "invalid_manifest_json".to_string(),
                level: DiagnosticLevel::Warning,
                message: format!("Failed to parse package.json manifest: {err}"),
                location: RelativeSourceLocation::new("package.json", None, None, None).ok(),
                retryable: false,
            });
            None
        }
    };

    let lockfile: RawLockfile = match serde_json::from_str(lockfile_json) {
        Ok(l) => l,
        Err(err) => {
            issues.push(DiagnosticIssue {
                code: "invalid_lockfile_json".to_string(),
                level: DiagnosticLevel::Error,
                message: format!("Failed to parse npm lockfile JSON: {err}"),
                location: RelativeSourceLocation::new(&safe_lock_path, None, None, None).ok(),
                retryable: false,
            });
            return ParsedInventory {
                project_name: manifest
                    .and_then(|m| m.name)
                    .unwrap_or_else(|| "unknown".to_string()),
                parser_version: NPM_V3_PARSER_VERSION.to_string(),
                root_id: None,
                occurrences: vec![],
                edges: vec![],
                reverse_edges: BTreeMap::new(),
                issues,
            };
        }
    };

    if lockfile.lockfile_version != Some(3) {
        issues.push(DiagnosticIssue {
            code: "unsupported_lockfile_version".to_string(),
            level: DiagnosticLevel::Error,
            message: format!(
                "Unsupported npm lockfileVersion {:?}; this parser supports lockfileVersion 3 only.",
                lockfile.lockfile_version
            ),
            location: RelativeSourceLocation::new(&safe_lock_path, None, None, Some("lockfileVersion".to_string())).ok(),
            retryable: false,
        });
        return ParsedInventory {
            project_name: lockfile
                .name
                .or_else(|| manifest.and_then(|m| m.name))
                .unwrap_or_else(|| "unknown".to_string()),
            parser_version: NPM_V3_PARSER_VERSION.to_string(),
            root_id: None,
            occurrences: vec![],
            edges: vec![],
            reverse_edges: BTreeMap::new(),
            issues,
        };
    }

    let Some(packages) = lockfile.packages else {
        issues.push(DiagnosticIssue {
            code: "missing_packages_map".to_string(),
            level: DiagnosticLevel::Error,
            message: "npm v3 lockfile is missing the 'packages' map.".to_string(),
            location: RelativeSourceLocation::new(&safe_lock_path, None, None, Some("packages".to_string())).ok(),
            retryable: false,
        });
        return ParsedInventory {
            project_name: lockfile
                .name
                .or_else(|| manifest.and_then(|m| m.name))
                .unwrap_or_else(|| "unknown".to_string()),
            parser_version: NPM_V3_PARSER_VERSION.to_string(),
            root_id: None,
            occurrences: vec![],
            edges: vec![],
            reverse_edges: BTreeMap::new(),
            issues,
        };
    };

    if !packages.contains_key("") {
        issues.push(DiagnosticIssue {
            code: "missing_root_entry".to_string(),
            level: DiagnosticLevel::Error,
            message: "npm v3 lockfile 'packages' map is missing the root \"\" entry.".to_string(),
            location: RelativeSourceLocation::new(&safe_lock_path, None, None, Some("packages.\"\"".to_string())).ok(),
            retryable: false,
        });
    }

    let project_name = lockfile
        .name
        .or_else(|| packages.get("").and_then(|p| p.name.clone()))
        .or_else(|| manifest.as_ref().and_then(|m| m.name.clone()))
        .unwrap_or_else(|| "unnamed-project".to_string());

    let mut locator_to_id: BTreeMap<String, String> = BTreeMap::new();
    let mut occurrences = Vec::new();

    for (locator, pkg) in &packages {
        let is_root = locator.is_empty();
        let occ_id = stable_id("occ", &[project_key, locator]);
        locator_to_id.insert(locator.clone(), occ_id.clone());

        let original_name = if is_root {
            pkg.name
                .clone()
                .or_else(|| manifest.as_ref().and_then(|m| m.name.clone()))
                .unwrap_or_else(|| project_name.clone())
        } else {
            pkg.name
                .clone()
                .or_else(|| extract_name_from_locator(locator))
                .unwrap_or_else(|| locator.clone())
        };
        let canonical_name = original_name.to_ascii_lowercase();

        let version = match pkg
            .version
            .clone()
            .or_else(|| {
                if is_root {
                    manifest.as_ref().and_then(|m| m.version.clone())
                } else {
                    None
                }
            }) {
            Some(v) if !v.trim().is_empty() => ResolvedVersion::Exact { value: v },
            _ => ResolvedVersion::Unresolved {
                constraint: None,
                reason: "Missing exact version in npm v3 lockfile entry.".to_string(),
            },
        };

        occurrences.push(Occurrence {
            id: occ_id,
            relative_locator: locator.clone(),
            workspace: ".".to_string(),
            ecosystem: "npm".to_string(),
            original_name,
            canonical_name,
            version,
            source_classification: classify_resolved_source(pkg.resolved.as_deref(), is_root),
            target_platform: None,
            observation: None,
            is_dev: pkg.dev,
            is_optional: pkg.optional,
        });
    }

    let mut edges = Vec::new();
    let mut reverse_edges: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for (parent_locator, pkg) in &packages {
        let Some(parent_id) = locator_to_id.get(parent_locator) else {
            continue;
        };
        let dep_groups: [(&str, EdgeKind, &BTreeMap<String, String>); 4] = [
            ("dependencies", EdgeKind::Runtime, &pkg.dependencies),
            ("devDependencies", EdgeKind::Dev, &pkg.dev_dependencies),
            (
                "optionalDependencies",
                EdgeKind::Optional,
                &pkg.optional_dependencies,
            ),
            ("peerDependencies", EdgeKind::Peer, &pkg.peer_dependencies),
        ];

        for (group_name, kind, deps) in dep_groups {
            for (dep_name, requested_range) in deps {
                let source_location = RelativeSourceLocation::new(
                    &safe_lock_path,
                    None,
                    None,
                    Some(format!("packages.\"{parent_locator}\".{group_name}.{dep_name}")),
                )
                .ok()
                .unwrap_or(RelativeSourceLocation {
                    file: safe_lock_path.clone(),
                    line: None,
                    column: None,
                    locator: None,
                });

                match resolve_npm_locator(&packages, parent_locator, dep_name) {
                    Some(target_locator) => {
                        if let Some(target_id) = locator_to_id.get(&target_locator) {
                            reverse_edges
                                .entry(target_id.clone())
                                .or_default()
                                .push(parent_id.clone());
                            edges.push(DependencyEdge {
                                parent_id: parent_id.clone(),
                                target: EdgeTarget::Occurrence {
                                    id: target_id.clone(),
                                },
                                requested_name: dep_name.clone(),
                                requested_range: requested_range.clone(),
                                kind,
                                source_location,
                                confidence: EdgeConfidence::Exact,
                            });
                        }
                    }
                    None => {
                        let reason = format!(
                            "Dependency '{dep_name}' ({requested_range}) declared by '{parent_locator}' is absent from the lockfile."
                        );
                        issues.push(DiagnosticIssue {
                            code: "unresolved_dependency".to_string(),
                            level: DiagnosticLevel::Warning,
                            message: reason.clone(),
                            location: Some(source_location.clone()),
                            retryable: false,
                        });
                        edges.push(DependencyEdge {
                            parent_id: parent_id.clone(),
                            target: EdgeTarget::Unresolved { reason },
                            requested_name: dep_name.clone(),
                            requested_range: requested_range.clone(),
                            kind,
                            source_location,
                            confidence: EdgeConfidence::Partial,
                        });
                    }
                }
            }
        }
    }

    for parents in reverse_edges.values_mut() {
        parents.sort();
        parents.dedup();
    }

    ParsedInventory {
        project_name,
        parser_version: NPM_V3_PARSER_VERSION.to_string(),
        root_id: locator_to_id.get("").cloned(),
        occurrences,
        edges,
        reverse_edges,
        issues,
    }
}
