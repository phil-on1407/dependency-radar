use philon_radar_engine::github::Repository;

#[test]
fn accepts_public_repository_urls_only() {
    let repo = Repository::parse("https://github.com/Example/Tools.git/").unwrap();
    assert_eq!(repo.name(), "example/tools");
    assert_eq!(
        repo.key(),
        Repository::parse("https://github.com/example/tools")
            .unwrap()
            .key()
    );
    for url in [
        "http://github.com/a/b",
        "https://github.com@host/a/b",
        "https://github.com/a/b/tree/main",
        "https://github.com/a/b?token=x",
        "https://github.com/a/..",
        "https://github.com/a/%2e%2e",
        "https://evil.test/a/b",
    ] {
        assert!(Repository::parse(url).is_err());
    }
}

#[test]
#[ignore = "explicit public GitHub network smoke only"]
fn imports_public_dependencies_without_a_checkout_or_advisory_requests() {
    use philon_radar_engine::scan::scan_github;
    use philon_radar_local::CancellationFlag;
    use philon_radar_storage::Storage;
    let repo = Repository::parse("https://github.com/npm/node-semver").unwrap();
    let mut store = Storage::open_in_memory().unwrap();
    let result = scan_github(
        &repo,
        &mut store,
        &CancellationFlag::new(),
        None,
        None,
        |_| {},
    )
    .unwrap();
    assert!(result
        .payload
        .scan
        .lockfile_hashes
        .contains_key("package.json"));
    assert!(!result.payload.occurrences.is_empty());
    assert_eq!(result.coverage.checked_count, 0);
    assert_eq!(
        store
            .latest_good_scan(&repo.key())
            .unwrap()
            .unwrap()
            .scan_id,
        result.scan_id
    );
}

#[test]
fn saved_github_projects_do_not_need_a_local_directory() {
    let repo = Repository::parse("https://github.com/example/tools").unwrap();
    let mut db = philon_radar_storage::Storage::open_in_memory().unwrap();
    let mut env: philon_radar_core::ProtocolEnvelope<philon_radar_core::ScanReport> =
        serde_json::from_str(include_str!("../../../examples/protocol/full-scan.v1.json")).unwrap();
    env.payload.scan.is_sample = false;
    env.payload.scan.project_key = repo.key();
    env.payload.scan.mode = philon_radar_core::ScanMode::AuthorizedOnline;
    env.payload
        .scan
        .lockfile_hashes
        .insert("web/package.json".into(), "test".into());
    db.upsert_project(&repo.key(), repo.name(), &repo.url())
        .unwrap();
    db.save_scan_snapshot(&env).unwrap();
    let rows = philon_radar_engine::portfolio::rows(&db).unwrap();
    assert!(rows[0].github && !rows[0].missing);
    assert!(rows[0].files.iter().any(|f| f == "web/package.json"));
    assert!(!philon_radar_engine::github::available(
        &repo.key(),
        "https://github.com/example/other"
    ));
    db.delete_project(&repo.key()).unwrap();
    assert!(philon_radar_engine::portfolio::rows(&db)
        .unwrap()
        .is_empty());
}
