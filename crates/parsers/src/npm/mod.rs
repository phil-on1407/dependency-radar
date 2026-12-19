use std::collections::{BTreeMap, BTreeSet};

use philon_radar_core::{
    stable_id, validate_relative_path, DependencyEdge, DependencyPath, DiagnosticIssue,
    DiagnosticLevel, EdgeConfidence, EdgeKind, EdgeTarget, Occurrence, RelativeSourceLocation,
    ResolvedVersion, SourceClassification,
};
use serde::Deserialize;

pub const NPM_PARSER_VERSION: &str = "npm-v2-v3/0.2.0";
pub const NPM_V3_PARSER_VERSION: &str = NPM_PARSER_VERSION;
pub const DEFAULT_MAX_PATHS_PER_TARGET: usize = 64;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawManifest {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    version: Option<String>,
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
struct RawLockPackage {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    resolved: Option<String>,
    #[serde(default)]
    link: bool,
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
    // Note: lockfileVersion 2 legacy `dependencies` field is intentionally NOT parsed
    // when `packages` is present to avoid double-counting occurrences and edges.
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
    pub fn occurrence_by_id(&self, id: &str) -> Option<&Occurrence> {
        self.occurrences.iter().find(|o| o.id == id)
    }

    /// Enumerates root-to-target logical paths with a path-local visited set so cycles terminate.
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

        #[allow(clippy::too_many_arguments)]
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

fn find_line_number(raw: &str, needle: &str) -> Option<u32> {
    let idx = raw.find(needle)?;
    Some((raw[..idx].bytes().filter(|&b| b == b'\n').count() + 1) as u32)
}

fn classify_resolved_source(resolved: Option<&str>, is_root: bool, is_link: bool) -> SourceClassification {
    if is_root || is_link {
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
    } else if let Some(host_and_rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    {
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

/// Parses an `npm:target@range` alias specifier, returning `(target_name, range)` when present.
fn parse_npm_alias_spec(spec: &str) -> Option<(String, String)> {
    let rest = spec.trim().strip_prefix("npm:")?;
    if rest.starts_with('@') {
        let after_scope = rest[1..].find('@')? + 1;
        Some((rest[..after_scope].to_string(), rest[after_scope + 1..].to_string()))
    } else if let Some((name, range)) = rest.split_once('@') {
        Some((name.to_string(), range.to_string()))
    } else {
        Some((rest.to_string(), "*".to_string()))
    }
}

fn extract_name_from_locator(locator: &str) -> Option<String> {
    if locator.is_empty() {
        return None;
    }
    if let Some(idx) = locator.rfind("node_modules/") {
        let tail = &locator[idx + "node_modules/".len()..];
        if !tail.is_empty() {
            return Some(tail.to_string());
        }
    }
    // Workspace entry locator such as "packages/web" -> last path segment.
    locator.rsplit('/').next().filter(|s| !s.is_empty()).map(str::to_string)
}

fn workspace_from_locator(locator: &str, base_workspace: &str) -> String {
    if locator.is_empty() || locator.starts_with("node_modules/") {
        return base_workspace.to_string();
    }
    if let Some(idx) = locator.find("/node_modules/") {
        let prefix = &locator[..idx];
        return if base_workspace == "." {
            prefix.to_string()
        } else {
            format!("{base_workspace}/{prefix}")
        };
    }
    if base_workspace == "." {
        locator.to_string()
    } else {
        format!("{base_workspace}/{locator}")
    }
}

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
        if let Some(nm_pos) = prefix.rfind("/node_modules/") {
            prefix.truncate(nm_pos);
        } else if prefix.starts_with("node_modules/") {
            prefix.clear();
        } else {
            // Inside a workspace package locator such as "packages/web": walk to root "".
            prefix.clear();
        }
    }
}

fn count_distinct_versions_for_name(
    packages: &BTreeMap<String, RawLockPackage>,
    dep_name: &str,
) -> BTreeSet<String> {
    let mut versions = BTreeSet::new();
    for (loc, pkg) in packages {
        let name_matches = pkg.name.as_deref() == Some(dep_name)
            || extract_name_from_locator(loc).as_deref() == Some(dep_name);
        if name_matches {
            if let Some(v) = &pkg.version {
                versions.insert(v.clone());
            }
        }
    }
    versions
}

fn workspace_prefix_for_lockfile(lockfile_rel_path: &str) -> String {
    match lockfile_rel_path.rsplit_once('/') {
        Some((dir, _)) => dir.to_string(),
        None => ".".to_string(),
    }
}

fn parse_manifest_only(
    project_key: &str,
    manifest_json: &str,
    manifest_rel_path: &str,
) -> ParsedInventory {
    let mut issues = Vec::new();
    let safe_path = validate_relative_path(manifest_rel_path).unwrap_or_else(|_| "package.json".to_string());
    let base_workspace = workspace_prefix_for_lockfile(&safe_path);

    let manifest: RawManifest = match serde_json::from_str(manifest_json) {
        Ok(m) => m,
        Err(err) => {
            issues.push(DiagnosticIssue {
                code: "invalid_manifest_json".to_string(),
                level: DiagnosticLevel::Error,
                message: format!("Failed to parse package.json manifest: {err}"),
                location: RelativeSourceLocation::new(&safe_path, None, None, None).ok(),
                retryable: false,
            });
            return ParsedInventory {
                project_name: "unknown".to_string(),
                parser_version: NPM_PARSER_VERSION.to_string(),
                root_id: None,
                occurrences: vec![],
                edges: vec![],
                reverse_edges: BTreeMap::new(),
                issues,
            };
        }
    };

    issues.push(DiagnosticIssue {
        code: "missing_lockfile".to_string(),
        level: DiagnosticLevel::Warning,
        message: "No package-lock.json found; manifest ranges are unresolved and exact versions are unknown.".to_string(),
        location: RelativeSourceLocation::new(&safe_path, Some(1), None, None).ok(),
        retryable: false,
    });

    let project_name = manifest
        .name
        .clone()
        .unwrap_or_else(|| "unnamed-project".to_string());
    let root_id = stable_id("occ", &[project_key, &base_workspace, ""]);

    let mut occurrences = vec![Occurrence {
        id: root_id.clone(),
        relative_locator: "".to_string(),
        workspace: base_workspace.clone(),
        ecosystem: "npm".to_string(),
        original_name: project_name.clone(),
        canonical_name: project_name.to_ascii_lowercase(),
        version: match manifest.version {
            Some(v) if !v.trim().is_empty() => ResolvedVersion::Exact { value: v },
            _ => ResolvedVersion::Unresolved {
                constraint: None,
                reason: "Manifest does not declare a version.".to_string(),
            },
        },
        source_classification: SourceClassification::LocalPath,
        target_platform: None,
        observation: None,
        is_dev: false,
        is_optional: false,
    }];

    let mut edges = Vec::new();
    let mut reverse_edges: BTreeMap<String, Vec<String>> = BTreeMap::new();

    let groups: [(&str, EdgeKind, &BTreeMap<String, String>); 4] = [
        ("dependencies", EdgeKind::Runtime, &manifest.dependencies),
        ("devDependencies", EdgeKind::Dev, &manifest.dev_dependencies),
        (
            "optionalDependencies",
            EdgeKind::Optional,
            &manifest.optional_dependencies,
        ),
        ("peerDependencies", EdgeKind::Peer, &manifest.peer_dependencies),
    ];

    for (group_name, kind, deps) in groups {
        for (dep_name, raw_range) in deps {
            let (canonical_raw, constraint) = parse_npm_alias_spec(raw_range)
                .unwrap_or_else(|| (dep_name.clone(), raw_range.clone()));
            let occ_id = stable_id("occ", &[project_key, &base_workspace, group_name, dep_name]);
            let source_location = RelativeSourceLocation::new(
                &safe_path,
                find_line_number(manifest_json, &format!("\"{dep_name}\"")),
                None,
                Some(format!("{group_name}.{dep_name}")),
            )
            .unwrap_or(RelativeSourceLocation {
                file: safe_path.clone(),
                line: None,
                column: None,
                locator: None,
            });
            occurrences.push(Occurrence {
                id: occ_id.clone(),
                relative_locator: format!("manifest:{group_name}:{dep_name}"),
                workspace: base_workspace.clone(),
                ecosystem: "npm".to_string(),
                original_name: dep_name.clone(),
                canonical_name: canonical_raw.to_ascii_lowercase(),
                version: ResolvedVersion::Unresolved {
                    constraint: Some(constraint),
                    reason: "No lockfile present; installed version is unknown.".to_string(),
                },
                source_classification: SourceClassification::Unknown,
                target_platform: None,
                observation: None,
                is_dev: kind == EdgeKind::Dev,
                is_optional: kind == EdgeKind::Optional,
            });
            reverse_edges.entry(occ_id.clone()).or_default().push(root_id.clone());
            edges.push(DependencyEdge {
                parent_id: root_id.clone(),
                target: EdgeTarget::Occurrence { id: occ_id },
                requested_name: dep_name.clone(),
                requested_range: raw_range.clone(),
                kind,
                source_location,
                confidence: EdgeConfidence::Partial,
            });
        }
    }

    ParsedInventory {
        project_name,
        parser_version: NPM_PARSER_VERSION.to_string(),
        root_id: Some(root_id),
        occurrences,
        edges,
        reverse_edges,
        issues,
    }
}

/// Parses an npm lockfile v2 or v3 (or a manifest-only directory when `lockfile_json` is `None`).
/// Legacy v2 `dependencies` blocks are ignored when `packages` is present to avoid double-counting.
pub fn parse_npm_lockfile(
    project_key: &str,
    manifest_json: Option<&str>,
    lockfile_json: Option<&str>,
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
                parser_version: NPM_PARSER_VERSION.to_string(),
                root_id: None,
                occurrences: vec![],
                edges: vec![],
                reverse_edges: BTreeMap::new(),
                issues,
            };
        }
    };

    let Some(lock_raw) = lockfile_json else {
        if let Some(manifest_raw) = manifest_json {
            let manifest_rel = if let Some((dir, _)) = safe_lock_path.rsplit_once('/') {
                format!("{dir}/package.json")
            } else {
                "package.json".to_string()
            };
            return parse_manifest_only(project_key, manifest_raw, &manifest_rel);
        }
        issues.push(DiagnosticIssue {
            code: "missing_lockfile".to_string(),
            level: DiagnosticLevel::Error,
            message: "Neither package-lock.json nor package.json was provided.".to_string(),
            location: RelativeSourceLocation::new(&safe_lock_path, None, None, None).ok(),
            retryable: false,
        });
        return ParsedInventory {
            project_name: "unknown".to_string(),
            parser_version: NPM_PARSER_VERSION.to_string(),
            root_id: None,
            occurrences: vec![],
            edges: vec![],
            reverse_edges: BTreeMap::new(),
            issues,
        };
    };

    let base_workspace = workspace_prefix_for_lockfile(&safe_lock_path);

    let manifest: Option<RawManifest> = manifest_json.and_then(|raw| match serde_json::from_str(raw) {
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
    });

    let lockfile: RawLockfile = match serde_json::from_str(lock_raw) {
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
                parser_version: NPM_PARSER_VERSION.to_string(),
                root_id: None,
                occurrences: vec![],
                edges: vec![],
                reverse_edges: BTreeMap::new(),
                issues,
            };
        }
    };

    if !matches!(lockfile.lockfile_version, Some(2) | Some(3)) {
        issues.push(DiagnosticIssue {
            code: "unsupported_lockfile_version".to_string(),
            level: DiagnosticLevel::Error,
            message: format!(
                "Unsupported npm lockfileVersion {:?}; this parser supports lockfileVersion 2 and 3 only (v1 is unsupported).",
                lockfile.lockfile_version
            ),
            location: RelativeSourceLocation::new(
                &safe_lock_path,
                find_line_number(lock_raw, "\"lockfileVersion\""),
                None,
                Some("lockfileVersion".to_string()),
            )
            .ok(),
            retryable: false,
        });
        return ParsedInventory {
            project_name: lockfile
                .name
                .or_else(|| manifest.and_then(|m| m.name))
                .unwrap_or_else(|| "unknown".to_string()),
            parser_version: NPM_PARSER_VERSION.to_string(),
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
            message: "npm lockfile is missing the 'packages' map required for v2/v3 parsing."
                .to_string(),
            location: RelativeSourceLocation::new(&safe_lock_path, None, None, Some("packages".to_string())).ok(),
            retryable: false,
        });
        return ParsedInventory {
            project_name: lockfile
                .name
                .or_else(|| manifest.and_then(|m| m.name))
                .unwrap_or_else(|| "unknown".to_string()),
            parser_version: NPM_PARSER_VERSION.to_string(),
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
            message: "npm lockfile 'packages' map is missing the root \"\" entry.".to_string(),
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
    let mut link_targets: BTreeMap<String, String> = BTreeMap::new();
    let mut occurrences = Vec::new();

    for (locator, pkg) in &packages {
        let is_root = locator.is_empty();
        let occ_id = if base_workspace == "." {
            stable_id("occ", &[project_key, locator])
        } else {
            stable_id("occ", &[project_key, &base_workspace, locator])
        };

        if pkg.link {
            if let Some(target) = &pkg.resolved {
                if packages.contains_key(target) {
                    link_targets.insert(locator.clone(), target.clone());
                }
            }
        }
        locator_to_id.insert(locator.clone(), occ_id.clone());

        let declared_name = if is_root {
            pkg.name
                .clone()
                .or_else(|| manifest.as_ref().and_then(|m| m.name.clone()))
                .unwrap_or_else(|| project_name.clone())
        } else {
            extract_name_from_locator(locator)
                .or_else(|| pkg.name.clone())
                .unwrap_or_else(|| locator.clone())
        };
        let canonical_raw = if is_root {
            declared_name.clone()
        } else {
            pkg.name.clone().unwrap_or_else(|| declared_name.clone())
        };

        let version = match pkg.version.clone().or_else(|| {
            if is_root {
                manifest.as_ref().and_then(|m| m.version.clone())
            } else {
                None
            }
        }) {
            Some(v) if !v.trim().is_empty() => ResolvedVersion::Exact { value: v },
            _ if pkg.link => {
                // Linked workspace entry carries version on its resolved physical workspace package.
                let target_ver = pkg
                    .resolved
                    .as_ref()
                    .and_then(|t| packages.get(t))
                    .and_then(|tp| tp.version.clone());
                match target_ver {
                    Some(v) if !v.trim().is_empty() => ResolvedVersion::Exact { value: v },
                    _ => ResolvedVersion::Unresolved {
                        constraint: None,
                        reason: "Workspace link target has no exact version.".to_string(),
                    },
                }
            }
            _ => ResolvedVersion::Unresolved {
                constraint: None,
                reason: "Missing exact version in npm lockfile entry.".to_string(),
            },
        };

        occurrences.push(Occurrence {
            id: occ_id,
            relative_locator: locator.clone(),
            workspace: workspace_from_locator(locator, &base_workspace),
            ecosystem: "npm".to_string(),
            original_name: declared_name,
            canonical_name: canonical_raw.to_ascii_lowercase(),
            version,
            source_classification: classify_resolved_source(pkg.resolved.as_deref(), is_root, pkg.link),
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
                let line = find_line_number(lock_raw, &format!("\"{parent_locator}\""))
                    .or_else(|| find_line_number(lock_raw, &format!("\"{dep_name}\"")));
                let source_location = RelativeSourceLocation::new(
                    &safe_lock_path,
                    line,
                    None,
                    Some(format!("packages.\"{parent_locator}\".{group_name}.{dep_name}")),
                )
                .unwrap_or(RelativeSourceLocation {
                    file: safe_lock_path.clone(),
                    line,
                    column: None,
                    locator: None,
                });

                match resolve_npm_locator(&packages, parent_locator, dep_name) {
                    Some(mut target_locator) => {
                        // Follow workspace link pointers to the physical workspace occurrence.
                        if let Some(real_target) = link_targets.get(&target_locator) {
                            target_locator = real_target.clone();
                        }
                        if let Some(target_id) = locator_to_id.get(&target_locator) {
                            let mut confidence = EdgeConfidence::Exact;
                            if kind == EdgeKind::Peer {
                                let distinct = count_distinct_versions_for_name(&packages, dep_name);
                                if distinct.len() > 1 {
                                    confidence = EdgeConfidence::Partial;
                                    issues.push(DiagnosticIssue {
                                        code: "uncertain_peer_context".to_string(),
                                        level: DiagnosticLevel::Warning,
                                        message: format!(
                                            "Peer dependency '{dep_name}' ({requested_range}) for '{parent_locator}' has multiple versions present ({}).",
                                            distinct.into_iter().collect::<Vec<_>>().join(", ")
                                        ),
                                        location: Some(source_location.clone()),
                                        retryable: false,
                                    });
                                }
                            }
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
                                confidence,
                            });
                        }
                    }
                    None => {
                        if kind == EdgeKind::Optional {
                            issues.push(DiagnosticIssue {
                                code: "optional_dependency_omitted".to_string(),
                                level: DiagnosticLevel::Info,
                                message: format!(
                                    "Optional dependency '{dep_name}' ({requested_range}) declared by '{parent_locator}' is omitted from this lockfile."
                                ),
                                location: Some(source_location.clone()),
                                retryable: false,
                            });
                            edges.push(DependencyEdge {
                                parent_id: parent_id.clone(),
                                target: EdgeTarget::Unresolved {
                                    reason: format!("Optional dependency '{dep_name}' omitted."),
                                },
                                requested_name: dep_name.clone(),
                                requested_range: requested_range.clone(),
                                kind,
                                source_location,
                                confidence: EdgeConfidence::Partial,
                            });
                        } else if kind == EdgeKind::Peer {
                            let reason = format!(
                                "Peer dependency '{dep_name}' ({requested_range}) declared by '{parent_locator}' is not satisfied in the lockfile."
                            );
                            issues.push(DiagnosticIssue {
                                code: "uncertain_peer_context".to_string(),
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
                        } else {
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
    }

    for parents in reverse_edges.values_mut() {
        parents.sort();
        parents.dedup();
    }

    ParsedInventory {
        project_name,
        parser_version: NPM_PARSER_VERSION.to_string(),
        root_id: locator_to_id.get("").cloned(),
        occurrences,
        edges,
        reverse_edges,
        issues,
    }
}

/// Backward-compatible helper for npm v3 callers.
pub fn parse_npm_v3(
    project_key: &str,
    manifest_json: &str,
    lockfile_json: &str,
    lockfile_rel_path: &str,
) -> ParsedInventory {
    parse_npm_lockfile(project_key, Some(manifest_json), Some(lockfile_json), lockfile_rel_path)
}

/// Combines multiple independent npm lockfiles in a repository without ID collisions.
pub fn parse_npm_workspace_lockfiles(
    project_key: &str,
    lockfiles: &[(&str, Option<&str>, Option<&str>)],
) -> ParsedInventory {
    let mut combined_occurrences = Vec::new();
    let mut combined_edges = Vec::new();
    let mut combined_reverse: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut combined_issues = Vec::new();
    let mut root_id = None;
    let mut project_name = "workspace".to_string();

    for (idx, (rel_path, manifest_opt, lock_opt)) in lockfiles.iter().enumerate() {
        let parsed = parse_npm_lockfile(project_key, *manifest_opt, *lock_opt, rel_path);
        if idx == 0 {
            project_name = parsed.project_name;
            root_id = parsed.root_id;
        }
        combined_occurrences.extend(parsed.occurrences);
        combined_edges.extend(parsed.edges);
        for (k, v) in parsed.reverse_edges {
            combined_reverse.entry(k).or_default().extend(v);
        }
        combined_issues.extend(parsed.issues);
    }

    for parents in combined_reverse.values_mut() {
        parents.sort();
        parents.dedup();
    }

    ParsedInventory {
        project_name,
        parser_version: NPM_PARSER_VERSION.to_string(),
        root_id,
        occurrences: combined_occurrences,
        edges: combined_edges,
        reverse_edges: combined_reverse,
        issues: combined_issues,
    }
}
