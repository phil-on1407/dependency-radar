use philon_radar_core::{ScanMode, OSV_API_DESTINATION};
use philon_radar_engine::{
    monitor::probe, project_key_for_root, run_repository_scan, MonitorSettings,
    RepositoryScanOptions,
};
use philon_radar_local::CancellationFlag;
use philon_radar_storage::Storage;
use std::fs;

#[test]
fn monitor_rechecks_approval_and_never_schedules_changed_online_inputs() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let path = root.join("package-lock.json");
    fs::write(
        &path,
        include_str!("../../../fixtures/npm/v2-no-double-count/package-lock.json"),
    )
    .unwrap();
    let mut store = Storage::open_in_memory().unwrap();
    let key = project_key_for_root(root).unwrap();
    let env = run_repository_scan(RepositoryScanOptions {
        root,
        mode: ScanMode::AuthorizedOnline,
        check_installed: false,
        destination: OSV_API_DESTINATION,
        consent_policy: None,
        lookup: None,
        storage: Some(&mut store),
        cancel: &CancellationFlag::new(),
    })
    .unwrap();
    let settings = MonitorSettings {
        project_key: key.clone(),
        watch_lockfiles: true,
        daily_advisory_refresh: true,
        ..Default::default()
    };
    let now = chrono::Utc::now().timestamp() + 90000;
    let check = |s: &Storage| probe(s, &settings, &env.scan_id, now).unwrap();
    assert!(!check(&store).due);
    let approved = philon_radar_core::build_outbound_preview(
        OSV_API_DESTINATION,
        &env.payload.occurrences,
        None,
    )
    .unwrap()
    .candidate_public_keys
    .into_iter()
    .collect();
    store
        .save_consent_policy(&key, OSV_API_DESTINATION, "remembered", &approved)
        .unwrap();
    assert!(check(&store).due);
    store
        .revoke_consent_policy(&key, OSV_API_DESTINATION)
        .unwrap();
    assert!(!check(&store).due);
    store
        .save_consent_policy(&key, OSV_API_DESTINATION, "remembered", &approved)
        .unwrap();
    fs::write(&path, "{}").unwrap();
    assert!(check(&store).changed);
    assert!(!check(&store).due);
    fs::remove_file(path).unwrap();
    assert!(check(&store).changed);
}
