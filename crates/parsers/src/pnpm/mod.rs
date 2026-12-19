//! pnpm lockfile 9.0. Only importer entries are roots. A snapshot is a concrete
//! instance, while its package record supplies shared provenance and peer metadata.
pub(crate) mod yaml;

use std::collections::{BTreeMap, BTreeSet};

use philon_radar_core::{
    stable_id, validate_relative_path, DependencyEdge, DiagnosticIssue, DiagnosticLevel,
    EdgeConfidence, EdgeKind, EdgeTarget, Occurrence, RelativeSourceLocation, ResolvedVersion,
    SourceClassification,
};

use crate::ParsedInventory;
use yaml::{Mapping, Node};

pub const PNPM_PARSER_VERSION: &str = "pnpm-v9/0.1.0";

fn issue(path: &str, line: Option<u32>, code: &str, message: &str) -> DiagnosticIssue {
    DiagnosticIssue {
        code: code.into(),
        level: DiagnosticLevel::Error,
        message: message.into(),
        location: RelativeSourceLocation::new(path, line, None, None).ok(),
        retryable: false,
    }
}

fn field<'a>(map: &'a Mapping, key: &str) -> Option<&'a str> {
    map.get(key)?.scalar()
}

fn source(meta: &Mapping, name: &str) -> SourceClassification {
    use SourceClassification::*;
    let Some(resolution) = meta.get("resolution").and_then(Node::map) else {
        return Unknown;
    };
    match field(resolution, "type") {
        Some("git") => Git,
        Some("directory") => LocalPath,
        Some(_) => Unknown,
        None => match field(resolution, "tarball") {
            Some(url) if url.starts_with(&format!("https://registry.npmjs.org/{name}/-/")) => {
                PublicRegistry
            }
            Some(url) if url.starts_with("file:") => LocalPath,
            Some(_) => PrivateOrInternal,
            None => Unknown,
        },
    }
}

fn valid_name(name: &str) -> bool {
    let part = |s: &str| {
        !s.is_empty()
            && !s.starts_with(['.', '_'])
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    name.len() <= 214
        && match name.strip_prefix('@') {
            Some(scoped) => scoped
                .split_once('/')
                .is_some_and(|(scope, pkg)| part(scope) && part(pkg)),
            None => part(name),
        }
}

// Resolve a link lexically against its importer, never touching the filesystem.
fn workspace_link(importer: &str, link: &str) -> Option<String> {
    if link.starts_with('/') || link.contains([':', '\\']) || link.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for part in importer.split('/').chain(link.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(if parts.is_empty() {
        ".".into()
    } else {
        parts.join("/")
    })
}

fn base(key: &str) -> &str {
    key.split('(').next().unwrap_or(key)
}

pub fn parse_pnpm_lockfile(project: &str, text: &str, path: &str) -> ParsedInventory {
    let mut inv = ParsedInventory {
        project_name: "workspace".into(),
        parser_version: PNPM_PARSER_VERSION.into(),
        root_id: None,
        occurrences: vec![],
        edges: vec![],
        reverse_edges: BTreeMap::new(),
        issues: vec![],
    };
    let malformed = || {
        issue(path, None, "pnpm_malformed_lockfile",
        "Cannot read pnpm-lock.yaml. Expected one bounded YAML mapping without tags, anchors or duplicate keys.")
    };
    let Some(doc) = validate_relative_path(path)
        .ok()
        .and_then(|_| yaml::read(text))
    else {
        inv.issues.push(malformed());
        return inv;
    };
    if field(&doc, "lockfileVersion") != Some("9.0") {
        inv.issues.push(issue(
            path,
            doc.get("lockfileVersion").map(|n| n.line),
            "pnpm_unsupported_version",
            "Only pnpm lockfile version 9.0 is supported. Check the lockfileVersion field.",
        ));
        return inv;
    }
    let empty = Mapping::new();
    let section = |key: &str| doc.get(key).map_or(Some(&empty), Node::map);
    let (Some(importers), Some(packages), Some(snapshots)) = (
        section("importers"),
        section("packages"),
        section("snapshots"),
    ) else {
        inv.issues.push(malformed());
        return inv;
    };
    if importers.is_empty() {
        inv.issues.push(issue(
            path,
            None,
            "pnpm_missing_importers",
            "No pnpm importers found. Dependency paths are unknown.",
        ));
    }
    let dir = path.rsplit_once('/').map_or(".", |(d, _)| d);
    let mut roots = BTreeMap::new();
    let mut ids = BTreeMap::new();
    let mut parents = Vec::new();
    for (key, node) in importers {
        let Some(data) = node.map() else {
            inv.issues.push(malformed());
            continue;
        };
        if validate_relative_path(key).is_err() || workspace_link(".", key).as_ref() != Some(key) {
            inv.issues.push(issue(
                path,
                Some(node.line),
                "pnpm_invalid_importer",
                "Invalid relative pnpm importer path.",
            ));
            continue;
        }
        let workspace = match (dir, key.as_str()) {
            (".", _) => key.clone(),
            (_, ".") => dir.to_string(),
            _ => format!("{dir}/{key}"),
        };
        let id = stable_id("occ", &[project, path, "importer", key]);
        inv.root_id.get_or_insert(id.clone());
        roots.insert(key.as_str(), id.clone());
        parents.push((id.clone(), Some(key.as_str()), data, &empty));
        inv.occurrences.push(Occurrence {
            id,
            relative_locator: String::new(),
            workspace: workspace.clone(),
            ecosystem: "npm".into(),
            original_name: workspace.clone(),
            canonical_name: workspace,
            version: ResolvedVersion::Unresolved {
                constraint: None,
                reason: "Importer versions are absent from pnpm-lock.yaml.".into(),
            },
            source_classification: SourceClassification::LocalPath,
            target_platform: None,
            observation: None,
            is_dev: false,
            is_optional: false,
        });
    }

    let represented: BTreeSet<_> = snapshots.keys().map(|k| base(k)).collect();
    let missing = packages
        .iter()
        .filter(|(key, _)| !represented.contains(base(key)));
    for (key, node) in snapshots.iter().chain(missing) {
        let Some((name, version)) = base(key).rsplit_once('@').filter(|(n, _)| valid_name(n))
        else {
            inv.issues.push(issue(
                path,
                Some(node.line),
                "pnpm_unknown_package",
                "Cannot identify this pnpm package.",
            ));
            continue;
        };
        let meta = packages.get(base(key)).and_then(Node::map);
        let snapshot = snapshots.get(key).and_then(Node::map);
        if meta.is_none() || snapshot.is_none() {
            inv.issues.push(issue(path, Some(node.line), "pnpm_missing_record",
                "Missing pnpm package metadata or snapshot. Source or dependency paths are incomplete."));
        }
        let meta = meta.unwrap_or(&empty);
        let id = stable_id("occ", &[project, path, "snapshot", key]);
        let exact = semver::Version::parse(version).is_ok();
        let locator = if exact
            && key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"@/._-+()=".contains(&b))
        {
            format!("{path}#{key}")
        } else {
            format!("{path}#{id}")
        };
        let version = if exact {
            ResolvedVersion::Exact {
                value: version.into(),
            }
        } else {
            inv.issues.push(issue(
                path,
                Some(node.line),
                "pnpm_unresolved_version",
                "No exact npm SemVer in this pnpm snapshot.",
            ));
            ResolvedVersion::Unresolved {
                constraint: None,
                reason: "No exact npm SemVer.".into(),
            }
        };
        inv.occurrences.push(Occurrence {
            id: id.clone(),
            relative_locator: locator,
            workspace: dir.into(),
            ecosystem: "npm".into(),
            original_name: name.into(),
            canonical_name: name.to_ascii_lowercase(),
            version,
            source_classification: source(meta, name),
            target_platform: None,
            observation: None,
            is_dev: false,
            is_optional: snapshot.and_then(|s| field(s, "optional")) == Some("true"),
        });
        if let Some(data) = snapshot {
            ids.insert(key.as_str(), id.clone());
            parents.push((
                id,
                None,
                data,
                meta.get("peerDependencies")
                    .and_then(Node::map)
                    .unwrap_or(&empty),
            ));
        }
    }

    for (parent, importer, data, peers) in parents {
        for (section, kind) in [
            ("dependencies", EdgeKind::Runtime),
            ("devDependencies", EdgeKind::Dev),
            ("optionalDependencies", EdgeKind::Optional),
        ] {
            let Some(group) = data.get(section) else {
                continue;
            };
            let Some(deps) = group.map() else {
                inv.issues.push(malformed());
                continue;
            };
            for (name, dep) in deps {
                let reference = dep
                    .scalar()
                    .or_else(|| field(dep.map()?, "version"))
                    .unwrap_or("");
                let range = dep
                    .map()
                    .and_then(|map| field(map, "specifier"))
                    .unwrap_or(reference);
                let link = reference.strip_prefix("link:");
                let target = if let Some(link) = link {
                    workspace_link(importer.unwrap_or("."), link)
                        .and_then(|k| roots.get(k.as_str()))
                } else {
                    let reference = reference.strip_prefix("npm:").unwrap_or(reference);
                    let key = if base(reference).contains('@') {
                        reference.into()
                    } else {
                        format!("{name}@{reference}")
                    };
                    ids.get(key.as_str())
                };
                let (target, confidence) = if let Some(id) = target {
                    inv.reverse_edges
                        .entry(id.clone())
                        .or_default()
                        .push(parent.clone());
                    (
                        EdgeTarget::Occurrence { id: id.clone() },
                        EdgeConfidence::Exact,
                    )
                } else {
                    let (code, reason) = if link.is_some() {
                        (
                            "pnpm_missing_workspace",
                            "Workspace link has no matching importer in this pnpm lockfile.",
                        )
                    } else {
                        ("pnpm_missing_snapshot", "Dependency has no matching pnpm snapshot. Check the locked version and peer context.")
                    };
                    inv.issues.push(issue(path, Some(dep.line), code, reason));
                    (
                        EdgeTarget::Unresolved {
                            reason: reason.into(),
                        },
                        EdgeConfidence::Partial,
                    )
                };
                inv.edges.push(DependencyEdge {
                    parent_id: parent.clone(),
                    target,
                    requested_name: name.clone(),
                    requested_range: if range.contains("://") || range.starts_with("file:") {
                        "non-registry".into()
                    } else {
                        range.into()
                    },
                    kind: if kind == EdgeKind::Runtime && peers.contains_key(name) {
                        EdgeKind::Peer
                    } else {
                        kind
                    },
                    source_location: RelativeSourceLocation::new(path, Some(dep.line), None, None)
                        .unwrap(),
                    confidence,
                });
            }
        }
    }
    inv
}
