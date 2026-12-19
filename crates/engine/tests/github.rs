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
