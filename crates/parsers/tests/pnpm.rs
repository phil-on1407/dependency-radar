use philon_radar_core::{
    build_outbound_preview, EdgeKind, EdgeTarget, SourceClassification, OSV_API_DESTINATION,
};
use philon_radar_parsers::{parse_pnpm_lockfile, ParsedInventory};

const LOCK: &str = include_str!("../../../fixtures/pnpm/pnpm-lock.yaml");

fn parse(input: &str) -> ParsedInventory {
    parse_pnpm_lockfile("example", input, "web/pnpm-lock.yaml")
}

#[test]
fn peers_stay_distinct_while_shared_nodes_and_osv_keys_deduplicate() {
    let inv = parse(LOCK);
    assert!(inv.issues.is_empty(), "{:?}", inv.issues);
    assert_eq!(inv.occurrences.len(), 8);
    let widgets: Vec<_> = inv
        .occurrences
        .iter()
        .filter(|o| o.canonical_name == "@demo/widget")
        .collect();
    assert_eq!(widgets.len(), 2);
    assert_ne!(widgets[0].id, widgets[1].id);
    assert!(widgets[0].relative_locator.contains("(host@1.0.0)"));
    let alias = inv
        .edges
        .iter()
        .find(|e| e.requested_name == "widget")
        .unwrap();
    assert_eq!(alias.requested_range, "npm:@demo/widget@^2");
    assert_eq!(alias.source_location.line, Some(11));
    assert_eq!(alias.source_location.file, "web/pnpm-lock.yaml");
    assert_eq!(
        alias.target,
        EdgeTarget::Occurrence {
            id: widgets[0].id.clone()
        }
    );
    assert_eq!(
        inv.edges
            .iter()
            .filter(|e| e.kind == EdgeKind::Peer)
            .count(),
        2
    );
    let shared = inv
        .occurrences
        .iter()
        .find(|o| o.canonical_name == "shared")
        .unwrap();
    assert!(shared.relative_locator.contains("(patch_hash=abc123)"));
    assert_eq!(shared.version.exact_value(), Some("1.0.0"));
    let (routes, capped) = inv.paths_to_occurrence(&shared.id, 10);
    assert!(!capped);
    assert_eq!(routes.len(), 2);
    assert_eq!(routes[0].effective_scope, EdgeKind::Runtime);
    assert_eq!(routes[1].effective_scope, EdgeKind::Dev);
    assert!(inv.paths_to_occurrence(&shared.id, 1).1);
    let links: Vec<_> = inv
        .edges
        .iter()
        .filter(|e| e.requested_name == "local")
        .collect();
    assert_eq!(links[0].kind, EdgeKind::Optional);
    assert_eq!(links[0].target, links[1].target);
    assert!(inv
        .occurrences
        .iter()
        .any(|o| o.workspace == "web/packages/local"));
    let preview = build_outbound_preview(OSV_API_DESTINATION, &inv.occurrences, None).unwrap();
    assert_eq!(preview.candidate_public_keys, ["npm/@demo/widget@2.0.0"]);
    assert!(inv
        .occurrences
        .iter()
        .any(|o| o.source_classification == SourceClassification::PrivateOrInternal));
}

#[test]
fn rejects_unsafe_yaml_and_other_generations() {
    for input in [
        include_str!("../../../fixtures/pnpm/malformed.yaml"),
        "lockfileVersion: '9.0'\nimporters: []",
        "x: &a [1]\ny: *a",
        "x: !!str abc",
        "x: !object {}",
        "x: 1\nx: 2",
        "x: {<<: {}}",
        "x: 1\n---\ny: 2",
    ] {
        let inv = parse(&format!("{LOCK}\n{input}"));
        assert!(inv.occurrences.is_empty(), "{input}");
        assert_eq!(inv.issues[0].code, "pnpm_malformed_lockfile");
    }
    assert_eq!(
        parse("lockfileVersion: '6.0'").issues[0].code,
        "pnpm_unsupported_version"
    );
    assert!(parse_pnpm_lockfile("x", LOCK, "../bad")
        .occurrences
        .is_empty());
    let deep = format!("{LOCK}\nx: {}{}", "[".repeat(80), "]".repeat(80));
    assert!(parse(&deep).occurrences.is_empty());
}

#[test]
fn incomplete_data_does_not_guess_targets_or_erase_inventory() {
    let inv = parse(
        &LOCK
            .replace("link:../../packages/local", "link:../../../outside")
            .replace("      host: 1.0.0", "      host: ^1"),
    );
    assert_eq!(
        inv.edges
            .iter()
            .filter(|e| matches!(e.target, EdgeTarget::Unresolved { .. }))
            .count(),
        3
    );
    let partial = parse(LOCK.split("snapshots:").next().unwrap());
    assert!(partial
        .occurrences
        .iter()
        .any(|o| o.canonical_name == "shared"));
    assert!(!partial.issues.is_empty());
    let cycle = parse(&LOCK.replace("  packages/local: {}", "  packages/local:\n    dependencies:\n      a: {specifier: 'workspace:*', version: 'link:../../apps/a'}"));
    assert!(cycle.issues.is_empty());
    assert!(!cycle.count_logical_routes(100).1);
}
