use std::fs;
use std::path::PathBuf;

use philon_radar_core::{EdgeKind, EdgeTarget, SourceClassification};
use philon_radar_parsers::{parse_npm_v3, DEFAULT_MAX_PATHS_PER_TARGET};

fn case_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/scan-cases")
        .join(name)
}

#[test]
fn parses_case_a_preserving_two_distinct_physical_copies() {
    let dir = case_dir("A");
    let manifest = fs::read_to_string(dir.join("package.json")).unwrap();
    let lock = fs::read_to_string(dir.join("package-lock.json")).unwrap();
    let inv = parse_npm_v3("proj_a", &manifest, &lock, "package-lock.json");

    assert!(inv.issues.is_empty(), "unexpected issues: {:?}", inv.issues);
    assert_eq!(inv.occurrences.len(), 5);

    let lodash_copies: Vec<_> = inv
        .occurrences
        .iter()
        .filter(|o| o.canonical_name == "lodash")
        .collect();
    assert_eq!(lodash_copies.len(), 2);
    for copy in &lodash_copies {
        assert_eq!(copy.version.exact_value(), Some("4.17.20"));
        assert_eq!(copy.source_classification, SourceClassification::PublicRegistry);
        let (paths, truncated) = inv.paths_to_occurrence(&copy.id, DEFAULT_MAX_PATHS_PER_TARGET);
        assert!(!truncated);
        assert_eq!(paths.len(), 1);
    }

    // Synthetic parents served from .invalid host must classify as PrivateOrInternal.
    let order_api = inv
        .occurrences
        .iter()
        .find(|o| o.canonical_name == "order-api")
        .unwrap();
    assert_eq!(
        order_api.source_classification,
        SourceClassification::PrivateOrInternal
    );
}

#[test]
fn parses_case_b_distinguishing_nested_versions_and_scopes() {
    let dir = case_dir("B");
    let manifest = fs::read_to_string(dir.join("package.json")).unwrap();
    let lock = fs::read_to_string(dir.join("package-lock.json")).unwrap();
    let inv = parse_npm_v3("proj_b", &manifest, &lock, "package-lock.json");

    assert!(inv.issues.is_empty());
    let lodash_copies: Vec<_> = inv
        .occurrences
        .iter()
        .filter(|o| o.canonical_name == "lodash")
        .collect();
    assert_eq!(lodash_copies.len(), 2);

    let old_copy = lodash_copies
        .iter()
        .find(|o| o.version.exact_value() == Some("4.17.20"))
        .unwrap();
    let (old_paths, _) = inv.paths_to_occurrence(&old_copy.id, DEFAULT_MAX_PATHS_PER_TARGET);
    assert_eq!(old_paths.len(), 1);
    assert_eq!(old_paths[0].direct_parent, "report-builder");
    assert_eq!(old_paths[0].effective_scope, EdgeKind::Dev);
    assert_eq!(inv.reverse_edges.get(&old_copy.id).map(Vec::len), Some(1));

    let new_copy = lodash_copies
        .iter()
        .find(|o| o.version.exact_value() == Some("4.17.21"))
        .unwrap();
    let (new_paths, _) = inv.paths_to_occurrence(&new_copy.id, DEFAULT_MAX_PATHS_PER_TARGET);
    assert_eq!(new_paths.len(), 1);
    assert_eq!(new_paths[0].direct_parent, "order-api");
    assert_eq!(new_paths[0].effective_scope, EdgeKind::Runtime);
}

#[test]
fn hoisted_diamond_distinguishes_one_copy_from_two_routes() {
    let manifest = r#"{"name":"diamond-app","version":"1.0.0"}"#;
    let lock = r#"{
      "name": "diamond-app",
      "lockfileVersion": 3,
      "packages": {
        "": {
          "name": "diamond-app",
          "version": "1.0.0",
          "dependencies": { "alpha": "1.0.0" },
          "devDependencies": { "beta": "1.0.0" }
        },
        "node_modules/alpha": {
          "version": "1.0.0",
          "resolved": "https://registry.npmjs.org/alpha/-/alpha-1.0.0.tgz",
          "dependencies": { "very-long-unfamiliar-helper-package": "2.0.0" }
        },
        "node_modules/beta": {
          "version": "1.0.0",
          "dev": true,
          "resolved": "https://registry.npmjs.org/beta/-/beta-1.0.0.tgz",
          "dependencies": { "very-long-unfamiliar-helper-package": "2.0.0" }
        },
        "node_modules/very-long-unfamiliar-helper-package": {
          "version": "2.0.0",
          "resolved": "https://registry.npmjs.org/very-long-unfamiliar-helper-package/-/2.0.0.tgz"
        }
      }
    }"#;

    let inv = parse_npm_v3("proj_diamond", manifest, lock, "package-lock.json");
    assert!(inv.issues.is_empty());

    let shared: Vec<_> = inv
        .occurrences
        .iter()
        .filter(|o| o.canonical_name == "very-long-unfamiliar-helper-package")
        .collect();
    // Exactly ONE physical copy.
    assert_eq!(shared.len(), 1);
    let (paths, truncated) = inv.paths_to_occurrence(&shared[0].id, DEFAULT_MAX_PATHS_PER_TARGET);
    assert!(!truncated);
    // TWO distinct logical routes.
    assert_eq!(paths.len(), 2);
    assert_eq!(paths[0].direct_parent, "alpha");
    assert_eq!(paths[0].effective_scope, EdgeKind::Runtime);
    assert_eq!(paths[1].direct_parent, "beta");
    assert_eq!(paths[1].effective_scope, EdgeKind::Dev);
    assert_eq!(inv.reverse_edges.get(&shared[0].id).map(Vec::len), Some(2));
}

#[test]
fn cyclic_graph_terminates_cleanly() {
    let manifest = r#"{"name":"cycle-app","version":"1.0.0"}"#;
    let lock = r#"{
      "name": "cycle-app",
      "lockfileVersion": 3,
      "packages": {
        "": { "name": "cycle-app", "version": "1.0.0", "dependencies": { "pkg-a": "1.0.0" } },
        "node_modules/pkg-a": { "version": "1.0.0", "dependencies": { "pkg-b": "1.0.0" } },
        "node_modules/pkg-b": { "version": "1.0.0", "dependencies": { "pkg-a": "1.0.0" } }
      }
    }"#;
    let inv = parse_npm_v3("proj_cycle", manifest, lock, "package-lock.json");
    let pkg_b = inv
        .occurrences
        .iter()
        .find(|o| o.canonical_name == "pkg-b")
        .unwrap();
    let (paths, truncated) = inv.paths_to_occurrence(&pkg_b.id, DEFAULT_MAX_PATHS_PER_TARGET);
    assert!(!truncated);
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0].steps, vec!["cycle-app", "pkg-a", "pkg-b"]);
}

#[test]
fn reports_structured_issues_for_malformed_json_and_missing_targets() {
    let bad = parse_npm_v3("p1", "{}", "{not valid json", "package-lock.json");
    assert!(bad.issues.iter().any(|i| i.code == "invalid_lockfile_json"));
    assert!(bad.root_id.is_none());

    let missing_lock = r#"{
      "name": "missing-app",
      "lockfileVersion": 3,
      "packages": {
        "": { "name": "missing-app", "version": "1.0.0", "dependencies": { "@acme/ghost": "^1.0.0" } }
      }
    }"#;
    let missing = parse_npm_v3("p2", "{}", missing_lock, "package-lock.json");
    assert!(missing.issues.iter().any(|i| i.code == "unresolved_dependency"));
    assert!(missing
        .edges
        .iter()
        .any(|e| matches!(e.target, EdgeTarget::Unresolved { .. })));

    let v2 = parse_npm_v3("p3", "{}", r#"{"lockfileVersion": 2, "packages": {"": {}}}"#, "package-lock.json");
    assert!(v2
        .issues
        .iter()
        .any(|i| i.code == "unsupported_lockfile_version"));
}
