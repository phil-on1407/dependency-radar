use std::fs;
use std::path::PathBuf;

use philon_radar_core::{
    EdgeConfidence, EdgeKind, ResolvedVersion, SourceClassification,
};
use philon_radar_parsers::{
    parse_npm_lockfile, parse_npm_workspace_lockfiles, DEFAULT_MAX_PATHS_PER_TARGET,
};
use serde_json::Value;

fn fixture_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/npm")
        .join(rel)
}

#[test]
fn v2_packages_map_does_not_double_count_legacy_dependencies() {
    let lock = fs::read_to_string(fixture_path("v2-no-double-count/package-lock.json")).unwrap();
    let expected: Value = serde_json::from_str(
        &fs::read_to_string(fixture_path("v2-no-double-count/expected.json")).unwrap(),
    )
    .unwrap();

    let inv = parse_npm_lockfile("proj_v2", None, Some(&lock), "package-lock.json");
    assert!(inv.issues.is_empty(), "issues: {:?}", inv.issues);
    assert_eq!(inv.occurrences.len(), expected["expectedOccurrences"].as_u64().unwrap() as usize);
    assert_eq!(inv.edges.len(), expected["expectedEdges"].as_u64().unwrap() as usize);

    let mut names: Vec<_> = inv.occurrences.iter().map(|o| o.canonical_name.as_str()).collect();
    names.sort();
    let exp_names: Vec<_> = expected["expectedCanonicalNames"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(names, exp_names);
}

#[test]
fn resolves_npm_aliases_and_workspace_links() {
    let lock = fs::read_to_string(fixture_path("aliases-and-workspaces/package-lock.json")).unwrap();
    let inv = parse_npm_lockfile("proj_ws", None, Some(&lock), "package-lock.json");
    assert!(inv.issues.is_empty(), "issues: {:?}", inv.issues);

    // Alias keeps originalName distinct from canonicalName.
    let alias = inv
        .occurrences
        .iter()
        .find(|o| o.relative_locator == "node_modules/fast-util")
        .unwrap();
    assert_eq!(alias.original_name, "fast-util");
    assert_eq!(alias.canonical_name, "real-util");
    assert_eq!(alias.version.exact_value(), Some("2.1.0"));

    // Workspace link resolves directly to physical packages/web occurrence.
    let web_occ = inv
        .occurrences
        .iter()
        .find(|o| o.relative_locator == "packages/web")
        .unwrap();
    assert_eq!(web_occ.workspace, "packages/web");
    let (paths, _) = inv.paths_to_occurrence(&web_occ.id, DEFAULT_MAX_PATHS_PER_TARGET);
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0].steps, vec!["mono-app", "app-web"]);
}

#[test]
fn detects_overlapping_peers_and_mixed_dev_runtime_scopes() {
    let lock = fs::read_to_string(fixture_path("peers-and-mixed-scope/package-lock.json")).unwrap();
    let inv = parse_npm_lockfile("proj_peer", None, Some(&lock), "package-lock.json");

    assert!(inv.issues.iter().any(|i| i.code == "uncertain_peer_context"));
    assert!(inv
        .edges
        .iter()
        .any(|e| e.kind == EdgeKind::Peer && e.confidence == EdgeConfidence::Partial));

    let shared = inv
        .occurrences
        .iter()
        .find(|o| o.canonical_name == "shared-core")
        .unwrap();
    let (paths, _) = inv.paths_to_occurrence(&shared.id, DEFAULT_MAX_PATHS_PER_TARGET);
    assert_eq!(paths.len(), 2);
    let scopes: Vec<EdgeKind> = paths.iter().map(|p| p.effective_scope).collect();
    assert!(scopes.contains(&EdgeKind::Runtime));
    assert!(scopes.contains(&EdgeKind::Dev));
}

#[test]
fn keeps_public_private_git_and_ambiguous_sources_distinct() {
    let lock = fs::read_to_string(fixture_path("public-private-collision/package-lock.json")).unwrap();
    let inv = parse_npm_lockfile("proj_col", None, Some(&lock), "package-lock.json");

    let pub_lodash = inv
        .occurrences
        .iter()
        .find(|o| o.relative_locator == "node_modules/public-wrap/node_modules/lodash")
        .unwrap();
    assert_eq!(pub_lodash.source_classification, SourceClassification::PublicRegistry);

    let priv_lodash = inv
        .occurrences
        .iter()
        .find(|o| o.relative_locator == "node_modules/private-wrap/node_modules/lodash")
        .unwrap();
    assert_eq!(priv_lodash.source_classification, SourceClassification::PrivateOrInternal);

    let git_dep = inv
        .occurrences
        .iter()
        .find(|o| o.canonical_name == "git-dep")
        .unwrap();
    assert_eq!(git_dep.source_classification, SourceClassification::Git);

    let ambig = inv
        .occurrences
        .iter()
        .find(|o| o.canonical_name == "ambig-dep")
        .unwrap();
    assert_eq!(ambig.source_classification, SourceClassification::Unknown);
}

#[test]
fn manifest_only_and_v1_never_appear_checked_and_include_line_spans() {
    let manifest = fs::read_to_string(fixture_path("manifest-only/package.json")).unwrap();
    let inv_manifest = parse_npm_lockfile("proj_m", Some(&manifest), None, "package-lock.json");
    assert!(inv_manifest.issues.iter().any(|i| i.code == "missing_lockfile"));
    assert!(inv_manifest
        .occurrences
        .iter()
        .filter(|o| o.relative_locator.starts_with("manifest:"))
        .all(|o| matches!(o.version, ResolvedVersion::Unresolved { .. })));
    assert!(inv_manifest.edges.iter().all(|e| e.source_location.line.is_some()));

    let v1 = fs::read_to_string(fixture_path("unsupported-v1/package-lock.json")).unwrap();
    let inv_v1 = parse_npm_lockfile("proj_v1", None, Some(&v1), "package-lock.json");
    assert!(inv_v1
        .issues
        .iter()
        .any(|i| i.code == "unsupported_lockfile_version" && i.location.as_ref().and_then(|l| l.line).is_some()));
    assert!(inv_v1.occurrences.is_empty());
}

#[test]
fn combines_multiple_lockfiles_without_id_collisions() {
    let lock = fs::read_to_string(fixture_path("v2-no-double-count/package-lock.json")).unwrap();
    let combined = parse_npm_workspace_lockfiles(
        "proj_multi",
        &[
            ("apps/a/package-lock.json", None, Some(&lock)),
            ("apps/b/package-lock.json", None, Some(&lock)),
        ],
    );
    assert_eq!(combined.occurrences.len(), 4);
    let unique_ids: std::collections::BTreeSet<_> =
        combined.occurrences.iter().map(|o| &o.id).collect();
    assert_eq!(unique_ids.len(), 4);
}
