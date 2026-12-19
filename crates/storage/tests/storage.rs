use std::collections::BTreeSet;
use std::fs;

use philon_radar_core::{
    CoverageSummary, EnvelopeStatus, ProtocolEnvelope, ScanCounts, ScanMetadata, ScanMode,
    ScanReport, PROTOCOL_SCHEMA_VERSION,
};
use philon_radar_storage::{CachedAdvisoryEntry, Storage, StorageError};
use tempfile::tempdir;

fn make_envelope(
    project_key: &str,
    scan_id: &str,
    status: EnvelopeStatus,
    complete: bool,
    canceled: bool,
    is_sample: bool,
) -> ProtocolEnvelope<ScanReport> {
    ProtocolEnvelope {
        schema_version: PROTOCOL_SCHEMA_VERSION.to_string(),
        request_id: format!("req_{scan_id}"),
        scan_id: scan_id.to_string(),
        status,
        coverage: CoverageSummary {
            scope_description: "npm".to_string(),
            denominator: 1,
            checked_count: if complete { 1 } else { 0 },
            failed_count: if complete { 0 } else { 1 },
            unresolved_count: 0,
            unsupported_count: 0,
            excluded_count: 0,
            stale_count: 0,
            not_requested_count: 0,
            complete,
            entries: vec![],
            sources: vec![],
        },
        payload: ScanReport {
            scan: ScanMetadata {
                project_key: project_key.to_string(),
                project_name: "demo-repo".to_string(),
                scope_description: "npm".to_string(),
                lockfile_hashes: Default::default(),
                parser_version: "npm-v2-v3/0.2.0".to_string(),
                started_at: "2026-12-19T00:00:00Z".to_string(),
                ended_at: "2026-12-19T00:00:01Z".to_string(),
                mode: ScanMode::LocalOnly,
                is_sample,
                canceled,
            },
            counts: ScanCounts {
                advisory_groups: if complete { Some(0) } else { None },
                distinct_affected_versions: if complete { Some(0) } else { None },
                physical_occurrences: 2,
                logical_routes: 1,
                affected_occurrences: 0,
                affected_routes: 0,
                unknown_routes: 0,
                path_count_is_lower_bound: false,
            },
            occurrences: vec![],
            edges: vec![],
            advisories: vec![],
            findings: vec![],
        },
        issues: vec![],
    }
}

#[test]
fn preserves_latest_good_snapshot_across_canceled_and_failed_writes() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("radar.sqlite3");
    let mut store = Storage::open(&db_path).unwrap();
    assert_eq!(store.schema_version().unwrap(), 3);

    store.upsert_project("proj_a", "Alpha", "/tmp/alpha").unwrap();
    store.upsert_project("proj_b", "Beta", "/tmp/beta").unwrap();

    // Sample snapshots are rejected from real project history.
    let sample = make_envelope("proj_a", "scan_sample", EnvelopeStatus::Completed, true, false, true);
    assert!(matches!(
        store.save_scan_snapshot(&sample),
        Err(StorageError::SampleScanForbidden)
    ));

    // Publish valid snapshot 1.
    let good = make_envelope("proj_a", "scan_1", EnvelopeStatus::Completed, true, false, false);
    store.save_scan_snapshot(&good).unwrap();
    assert_eq!(store.latest_good_scan("proj_a").unwrap().unwrap().scan_id, "scan_1");

    // Canceled scan MUST NOT replace the last good snapshot.
    let canceled = make_envelope("proj_a", "scan_canceled", EnvelopeStatus::Canceled, false, true, false);
    store.save_scan_snapshot(&canceled).unwrap();
    assert_eq!(store.latest_good_scan("proj_a").unwrap().unwrap().scan_id, "scan_1");

    // Duplicate scan_id fails cleanly inside transaction without losing scan_1.
    assert!(store.save_scan_snapshot(&good).is_err());
    assert_eq!(store.latest_good_scan("proj_a").unwrap().unwrap().scan_id, "scan_1");

    // Reopen from disk to prove durability & WAL recovery.
    drop(store);
    let mut reopened = Storage::open(&db_path).unwrap();
    assert_eq!(reopened.latest_good_scan("proj_a").unwrap().unwrap().scan_id, "scan_1");

    // Independent advisory cache clear does not delete scans.
    reopened
        .put_cached_advisory(&CachedAdvisoryEntry {
            cache_key: "npm/lodash@4.17.21".to_string(),
            source_id: "osv".to_string(),
            status: "ok".to_string(),
            payload_json: "[]".to_string(),
            source_modified: None,
            fetched_at: "2026-12-19T00:00:00Z".to_string(),
        })
        .unwrap();
    assert_eq!(reopened.clear_advisory_cache().unwrap(), 1);
    assert!(reopened.latest_good_scan("proj_a").unwrap().is_some());

    // Delete proj_a leaves proj_b untouched.
    assert!(reopened.delete_project("proj_a").unwrap());
    assert_eq!(reopened.list_projects().unwrap().len(), 1);
    assert_eq!(reopened.list_projects().unwrap()[0].project_key, "proj_b");
}

#[test]
fn supports_consent_policies_and_busy_contention_and_no_secret_leaks() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("radar.sqlite3");
    let mut store = Storage::open(&db_path).unwrap();
    store.upsert_project("proj_sec", "SecApp", "/tmp/CANARY_LOCAL_PATH").unwrap();

    let mut approved = BTreeSet::new();
    approved.insert("npm/lodash@4.17.21".to_string());
    store
        .save_consent_policy("proj_sec", "https://api.osv.dev", "remembered", &approved)
        .unwrap();
    let pol = store
        .get_consent_policy("proj_sec", "https://api.osv.dev")
        .unwrap()
        .unwrap();
    assert!(pol.revoked_at.is_none());
    assert!(pol.approved_keys.contains("npm/lodash@4.17.21"));

    assert!(store
        .revoke_consent_policy("proj_sec", "https://api.osv.dev")
        .unwrap());
    let revoked = store
        .get_consent_policy("proj_sec", "https://api.osv.dev")
        .unwrap()
        .unwrap();
    assert!(revoked.revoked_at.is_some());
    assert!(revoked.approved_keys.is_empty());

    // Second connection opens cleanly under WAL + busy_timeout.
    let mut conn2 = Storage::open(&db_path).unwrap();
    conn2.set_setting("theme", "\"dark\"").unwrap();
    assert_eq!(store.get_setting("theme").unwrap().as_deref(), Some("\"dark\""));

    // Portable scan envelope does not contain the local root path mapping.
    let env = make_envelope("proj_sec", "scan_sec", EnvelopeStatus::Completed, true, false, false);
    store.save_scan_snapshot(&env).unwrap();
    let loaded_json = serde_json::to_string(&store.get_scan("scan_sec").unwrap().unwrap()).unwrap();
    assert!(!loaded_json.contains("CANARY_LOCAL_PATH"));

    // Simulate future schema version -> explicit clean error rather than silent corruption.
    store
        .raw_connection()
        .execute(
            "INSERT INTO schema_migrations (version, name, applied_at) VALUES (99, 'future', '2027-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
    drop(conn2);
    drop(store);
    assert!(matches!(
        Storage::open(&db_path),
        Err(StorageError::UnsupportedSchemaVersion { found: 99, .. })
    ));

    // Verify DB file exists on disk cleanly.
    assert!(fs::metadata(&db_path).unwrap().len() > 0);
}

#[test]
fn relocates_root_and_persists_preferences_with_cascade_delete() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("prefs.sqlite3");
    let mut store = Storage::open(&db_path).unwrap();

    // Unknown project cannot be relocated.
    assert!(!store.relocate_project_root("missing", "/tmp/new").unwrap());

    store.upsert_project("proj_x", "Project X", "/tmp/old-x").unwrap();
    store
        .save_project_preferences("proj_x", "local_only", "{\"scope\":\"Runtime\"}")
        .unwrap();

    let prefs = store.get_project_preferences("proj_x").unwrap().unwrap();
    assert_eq!(prefs.scan_mode, "local_only");
    assert_eq!(prefs.filters_json, "{\"scope\":\"Runtime\"}");

    assert!(store.relocate_project_root("proj_x", "/tmp/new-x").unwrap());
    assert_eq!(
        store.get_local_root("proj_x").unwrap().as_deref(),
        Some("/tmp/new-x")
    );

    // Delete cascades to preferences and local_root_mappings.
    assert!(store.delete_project("proj_x").unwrap());
    assert!(store.get_project_preferences("proj_x").unwrap().is_none());
    assert!(store.get_local_root("proj_x").unwrap().is_none());
}

#[test]
fn persists_scoped_review_decisions_with_redacted_audit_and_renewal_revocation() {
    use philon_radar_core::{ReviewDecision, ReviewDecisionScope, ReviewDecisionStatus};

    let dir = tempdir().unwrap();
    let db_path = dir.path().join("decisions.sqlite3");
    let mut store = Storage::open(&db_path).unwrap();
    store.upsert_project("proj_d", "DecProj", "/tmp/dec").unwrap();

    let dec = ReviewDecision {
        decision_id: "dec_01".to_string(),
        scope: ReviewDecisionScope {
            project_key: "proj_d".to_string(),
            workspace: ".".to_string(),
            ecosystem: "npm".to_string(),
            canonical_package: "lodash".to_string(),
            package_version: "4.17.20".to_string(),
            advisory_id: "GHSA-35jh-r3h4-6jhm".to_string(),
        },
        status: ReviewDecisionStatus::AcceptedRisk,
        reason: "Temporary accept; key sk-secret999 not for logs".to_string(),
        owner: "phil".to_string(),
        created_at: "2026-12-19T00:00:00Z".to_string(),
        expires_at: Some("2026-12-25T00:00:00Z".to_string()),
        revoked_at: None,
    };
    store.save_review_decision(&dec).unwrap();
    assert!(store
        .renew_review_decision("dec_01", "2027-01-15T00:00:00Z", "phil", "2026-12-20T00:00:00Z")
        .unwrap());
    assert!(store
        .revoke_review_decision("dec_01", "phil", "2026-12-21T00:00:00Z")
        .unwrap());

    drop(store);
    let reopened = Storage::open(&db_path).unwrap();
    let loaded = reopened.list_review_decisions("proj_d").unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].expires_at.as_deref(), Some("2027-01-15T00:00:00Z"));
    assert!(loaded[0].revoked_at.is_some());

    let audit = reopened.list_decision_audit("dec_01").unwrap();
    assert_eq!(audit.len(), 3);
    assert!(!audit[0].redacted_note.contains("sk-secret999"));
    assert!(audit[0].redacted_note.contains("[REDACTED]"));
}

#[test]
fn corrupted_sqlite_file_returns_clean_error_without_panic() {
    let dir = tempdir().unwrap();
    let corrupt_path = dir.path().join("corrupt.sqlite3");
    fs::write(&corrupt_path, b"this is definitely not a valid sqlite database header").unwrap();
    let res = Storage::open(&corrupt_path);
    assert!(res.is_err(), "corrupted SQLite file must fail cleanly instead of panicking");
}

#[test]
fn legacy_osv_vectors_are_scored_without_rewriting_history() {
    use philon_radar_core::SeverityValue;
    let mut db=Storage::open_in_memory().unwrap();
    let mut scan:ProtocolEnvelope<ScanReport>=serde_json::from_str(include_str!("../../../examples/protocol/full-scan.v1.json")).unwrap();
    scan.payload.scan.is_sample=false;
    let legacy=SeverityValue::Known{scheme:"CVSS_V3".into(),score:None,label:Some("CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H".into())};
    scan.payload.advisories[0].severities=vec![legacy.clone()];
    scan.payload.findings[0].severity=legacy;
    let project=&scan.payload.scan.project_key;
    db.upsert_project(project,"local",".").unwrap();
    db.save_scan_snapshot(&scan).unwrap();
    let stored=||db.raw_connection().query_row("SELECT envelope_json FROM scans",[],|r|r.get::<_,String>(0)).unwrap();
    let original=stored();
    for loaded in [db.latest_good_scan(project).unwrap().unwrap(),db.get_scan(&scan.scan_id).unwrap().unwrap()] {
        let severity=&loaded.payload.findings[0].severity;
        assert!(matches!(severity,SeverityValue::Known{score:Some(7.5),..}));
        assert_eq!(severity,&loaded.payload.advisories[0].severities[0]);
    }
    assert_eq!(original,stored());
}
