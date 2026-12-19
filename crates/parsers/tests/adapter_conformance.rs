//! Shared adapter contract: identities, source evidence, traversable edges, and determinism.
use std::collections::BTreeSet;

use philon_radar_core::EdgeTarget;
use philon_radar_parsers::{parse_gemfile_lock, parse_npm_lockfile, parse_pnpm_lockfile};

#[test]
fn lockfile_adapters_produce_stable_referentially_consistent_inventories() {
    let parse = || {
        [
            parse_npm_lockfile(
                "mixed",
                None,
                Some(include_str!(
                    "../../../fixtures/npm/v2-no-double-count/package-lock.json"
                )),
                "package-lock.json",
            ),
            parse_gemfile_lock(
                "mixed",
                include_str!("../../../fixtures/ruby/Gemfile.lock"),
                "Gemfile.lock",
            ),
            parse_pnpm_lockfile(
                "mixed",
                include_str!("../../../fixtures/pnpm/pnpm-lock.yaml"),
                "pnpm-lock.yaml",
            ),
        ]
    };
    let mut seen = BTreeSet::new();
    for (inv, repeat) in parse().into_iter().zip(parse()) {
        assert_eq!(inv.occurrences, repeat.occurrences);
        assert_eq!(inv.edges, repeat.edges);
        assert!(inv.root_id.is_some());
        for occ in &inv.occurrences {
            assert!(seen.insert(occ.id.clone()));
        }
        for edge in &inv.edges {
            assert!(inv.occurrence_by_id(&edge.parent_id).is_some());
            edge.source_location.validate().unwrap();
            assert!(edge.source_location.line.is_some_and(|line| line > 0));
            if let EdgeTarget::Occurrence { id } = &edge.target {
                assert!(inv.occurrence_by_id(id).is_some());
                assert!(inv.reverse_edges[id].contains(&edge.parent_id));
                assert!(!inv.paths_to_occurrence(id, 10).0.is_empty());
            }
        }
        let (count, truncated) = inv.count_logical_routes(100);
        assert!(count > 0 && !truncated);
    }
}
