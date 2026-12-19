use philon_radar_core::{
    EnvelopeStatus, ProtocolEnvelope, ScanMode, ScanReport, OSV_API_DESTINATION,
};
use philon_radar_engine::portfolio::*;
use philon_radar_storage::Storage;
#[test]
fn projects_retain_last_checked_evidence_and_consent_is_isolated() {
    let mut store = Storage::open_in_memory().unwrap();
    let mut e: ProtocolEnvelope<ScanReport> =
        serde_json::from_str(include_str!("../../../examples/protocol/full-scan.v1.json")).unwrap();
    e.payload.scan.is_sample = false;
    for key in ["one", "two", "three"] {
        store.upsert_project(key, key, ".").unwrap();
        e.payload.scan.project_key = key.into();
        e.scan_id = key.into();
        e.payload.scan.mode = ScanMode::OfflineIndex;
        e.payload.findings[0].aliases = vec!["CVE-2025-0001".into()];
        store.save_scan_snapshot(&e).unwrap();
    }
    e.status = EnvelopeStatus::Incomplete;
    e.coverage.complete = false;
    e.coverage.checked_count = 0;
    e.payload.findings.clear();
    e.scan_id = "partial".into();
    store.save_scan_snapshot(&e).unwrap();
    let rows = rows(&store).unwrap();
    assert_eq!(rows.len(), 3);
    let third = rows.iter().find(|r| r.key == "three").unwrap();
    assert!(third.partial);
    assert_eq!(third.checked,0);
    assert!(rows.iter().find(|r|r.key=="one").unwrap().checked>0);
    assert!(third.stale);
    assert_eq!(third.alerts[0].id, "CVE-2025-0001");
    assert_eq!(third.alerts[0].paths.len(), 1);
    store
        .save_consent_policy(
            "one",
            OSV_API_DESTINATION,
            "remembered",
            &["npm/sample-lib@1.2.3".into()].into(),
        )
        .unwrap();
    assert!(consent(&store, "one").is_some());
    assert!(consent(&store, "two").is_none());
    store
        .revoke_consent_policy("one", OSV_API_DESTINATION)
        .unwrap();
    assert!(consent(&store, "one").is_none());
    store.delete_project("three").unwrap();
    assert_eq!(
        philon_radar_engine::portfolio::rows(&store).unwrap().len(),
        2
    );
}

#[test]
fn expired_approval_and_dated_kev() {
    let mut db = Storage::open_in_memory().unwrap();
    db.upsert_project("old", "old", ".").unwrap();
    db.save_consent_policy(
        "old",
        OSV_API_DESTINATION,
        "remembered",
        &["npm/x@1.0.0".into()].into(),
    )
    .unwrap();
    db.raw_connection()
        .execute(
            "UPDATE consent_policies SET updated_at='2000-01-01T00:00:00Z'",
            [],
        )
        .unwrap();
    assert!(consent(&db, "old").is_none());
    let catalog = kev(
        r#"{"dateReleased":"2020-01-01T00:00:00Z","vulnerabilities":[{"cveID":"CVE-2025-0001"}]}"#,
    )
    .unwrap();
    assert_eq!(catalog["stale"], true);
    assert_eq!(catalog["ids"][0], "CVE-2025-0001");
}

#[test]
fn trend_uses_latest_snapshot_each_day_and_does_not_treat_partial_as_zero() {
    let mut store = Storage::open_in_memory().unwrap();
    store.upsert_project("p","fixture",".").unwrap();
    let mut e: ProtocolEnvelope<ScanReport> = serde_json::from_str(include_str!("../../../examples/protocol/full-scan.v1.json")).unwrap();
    e.payload.scan.project_key="p".into();
    e.payload.scan.is_sample=false;
    e.payload.scan.mode=ScanMode::OfflineIndex;
    e.payload.scan.ended_at=chrono::Utc::now().to_rfc3339();
    store.save_scan_snapshot(&e).unwrap();
    assert_eq!(store.trend("p").unwrap()[0]["count"],1);
    e.scan_id="newer".into();
    e.coverage.complete=false;
    e.status=EnvelopeStatus::Incomplete;
    store.save_scan_snapshot(&e).unwrap();
    let trend=store.trend("p").unwrap();
    assert_eq!(trend.len(),1);
    assert_eq!(trend[0]["count"],1);
    assert_eq!(trend[0]["partial"],true);
    e.scan_id="partial-empty".into();
    e.payload.findings.clear();
    store.save_scan_snapshot(&e).unwrap();
    assert!(store.trend("p").unwrap()[0]["count"].is_null());
    assert!(store.trend("other").unwrap().is_empty());
}

#[test]
fn local_forecasts_keep_dated_zero_separate_from_missing_and_reject_future_feeds() {
    let raw=r#"{"data":[{"cve":"CVE-2026-1001","epss":"0","percentile":"0.01","date":"2020-01-01"}]}"#;
    let feed=epss(raw).unwrap();
    assert_eq!(feed["stale"],true);
    assert_eq!(feed["scores"]["CVE-2026-1001"],0.0);
    assert!(feed["scores"].get("CVE-2026-2002").is_none());
    assert!(epss(&raw.replace("2020","2999")).is_err());
    assert!(kev(r#"{"dateReleased":"2999-01-01T00:00:00Z","vulnerabilities":[]}"#).is_err());
}
