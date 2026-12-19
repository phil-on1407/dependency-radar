use std::path::PathBuf;

use philon_radar_core::{
    reject_fixture_for_mode, AdvisoryLookup, DemoCaseId, DemoModeToken, FixtureCaseReader,
    FixtureTransport, LookupKey, LookupResult, ScanMode, SourceFreshness, FIXTURE_DATE_PLACEHOLDER,
    FIXTURE_SIGNPOST,
};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/scan-cases")
}

#[test]
fn rejects_fixture_transport_outside_demo_mode() {
    for mode in [
        ScanMode::LocalOnly,
        ScanMode::OfflineIndex,
        ScanMode::AuthorizedOnline,
    ] {
        assert!(reject_fixture_for_mode(mode).is_err());
        assert!(DemoModeToken::for_mode(mode).is_err());
    }
    assert!(DemoModeToken::for_mode(ScanMode::DemoFixture).is_ok());
}

#[test]
fn fixture_lookup_keys_match_four_scenarios_and_retry_single_tuple() {
    let token = DemoModeToken::for_mode(ScanMode::DemoFixture).unwrap();
    let dir = fixtures_dir();
    let k_old = LookupKey::new("npm", "lodash", "4.17.20");
    let k_new = LookupKey::new("npm", "lodash", "4.17.21");
    let k_private = LookupKey::new("npm", "order-api", "1.0.0");

    // Case A: only 4.17.20 requested returns the synthetic advisory ID; private pkg is out of scope.
    let case_a = FixtureCaseReader::load(&dir, DemoCaseId::A).unwrap();
    let transport_a = FixtureTransport::new(token, &case_a);
    let res_a = transport_a.query_keys(&[k_old.clone(), k_private.clone()]);
    assert_eq!(res_a.len(), 2);
    assert_eq!(
        res_a.get("npm/lodash@4.17.20"),
        Some(&LookupResult::Ok {
            advisory_ids: vec!["GHSA-35jh-r3h4-6jhm".to_string()],
        })
    );
    assert!(matches!(
        res_a.get("npm/order-api@1.0.0"),
        Some(LookupResult::OutOfScope { .. })
    ));

    // Verify provenance signpost cannot appear as live data.
    let status = transport_a.source_status();
    assert!(status.is_sample);
    assert_eq!(status.freshness, SourceFreshness::SyntheticFixture);
    assert_eq!(status.updated_at.as_deref(), Some(FIXTURE_DATE_PLACEHOLDER));
    assert_eq!(status.note.as_deref(), Some(FIXTURE_SIGNPOST));

    // Case B: both versions return deterministic ok responses.
    let case_b = FixtureCaseReader::load(&dir, DemoCaseId::B).unwrap();
    let transport_b = FixtureTransport::new(token, &case_b);
    let res_b = transport_b.query_keys(&[k_old.clone(), k_new.clone()]);
    assert_eq!(
        res_b.get("npm/lodash@4.17.20"),
        Some(&LookupResult::Ok {
            advisory_ids: vec!["GHSA-35jh-r3h4-6jhm".to_string()],
        })
    );
    assert_eq!(
        res_b.get("npm/lodash@4.17.21"),
        Some(&LookupResult::Ok {
            advisory_ids: vec![],
        })
    );

    // Case C: 4.17.21 is complete and clean for this advisory.
    let case_c = FixtureCaseReader::load(&dir, DemoCaseId::C).unwrap();
    let transport_c = FixtureTransport::new(token, &case_c);
    let res_c = transport_c.query_keys(std::slice::from_ref(&k_new));
    assert_eq!(
        res_c.get("npm/lodash@4.17.21"),
        Some(&LookupResult::Ok {
            advisory_ids: vec![],
        })
    );

    // Case D: 4.17.21 times out and retry_key retries only that single unresolved tuple.
    let case_d = FixtureCaseReader::load(&dir, DemoCaseId::D).unwrap();
    let transport_d = FixtureTransport::new(token, &case_d);
    let res_d = transport_d.query_keys(std::slice::from_ref(&k_new));
    assert!(matches!(
        res_d.get("npm/lodash@4.17.21"),
        Some(LookupResult::Failed {
            retryable: true,
            ..
        })
    ));
    let retry_d = transport_d.retry_key(&k_new);
    assert!(matches!(
        retry_d,
        LookupResult::Failed {
            retryable: true,
            ..
        }
    ));

    // Fetch advisory record cleanly and verify synthetic marker.
    let adv = transport_a.fetch_advisory("GHSA-35jh-r3h4-6jhm").unwrap();
    assert!(adv.provenance.is_sample);
    assert_eq!(adv.provenance.freshness, SourceFreshness::SyntheticFixture);
    assert_eq!(adv.aliases, vec!["CVE-2021-23337".to_string()]);
}
