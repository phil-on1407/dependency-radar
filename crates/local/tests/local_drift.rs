use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use philon_radar_core::{
    compare_scans, CoverageSummary, LocalObservationStatus, Occurrence, ResolvedVersion,
    ScanCounts, ScanMetadata, ScanMode, ScanReport, SourceClassification,
};
use philon_radar_local::observe_installed_npm;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);
impl TempDir {
    fn new(label: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "philon_radar_drift_{label}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn write(&self, rel: &str, content: &str) -> PathBuf {
        let p = self.0.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&p, content).unwrap();
        p
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn make_occ(locator: &str, original: &str, canonical: &str, version: &str, class: SourceClassification) -> Occurrence {
    Occurrence {
        id: format!("occ_{locator}"),
        relative_locator: locator.to_string(),
        workspace: ".".to_string(),
        ecosystem: "npm".to_string(),
        original_name: original.to_string(),
        canonical_name: canonical.to_string(),
        version: ResolvedVersion::Exact {
            value: version.to_string(),
        },
        source_classification: class,
        target_platform: None,
        observation: None,
        is_dev: false,
        is_optional: false,
    }
}

#[test]
fn detects_missing_mismatch_unreadable_alias_and_symlink_escape() {
    let root = TempDir::new("main");
    let outside = TempDir::new("outside");
    let outside_pkg = outside.write("package.json", r#"{"name":"lodash","version":"4.17.19"}"#);

    // Nested mismatched public copy: lockfile expects 4.17.21, disk has 4.17.20.
    root.write(
        "node_modules/report-builder/node_modules/lodash/package.json",
        r#"{"name":"lodash","version":"4.17.20"}"#,
    );
    // Alias matches canonical name "real-util" at 2.1.0.
    root.write(
        "node_modules/fast-util/package.json",
        r#"{"name":"real-util","version":"2.1.0"}"#,
    );
    // Corrupt JSON metadata.
    root.write("node_modules/broken-pkg/package.json", "{corrupt");

    let mut occurrences = vec![
        make_occ(
            "node_modules/report-builder/node_modules/lodash",
            "lodash",
            "lodash",
            "4.17.21",
            SourceClassification::PublicRegistry,
        ),
        make_occ(
            "node_modules/missing-pkg",
            "missing-pkg",
            "missing-pkg",
            "1.0.0",
            SourceClassification::PublicRegistry,
        ),
        make_occ(
            "node_modules/fast-util",
            "fast-util",
            "real-util",
            "2.1.0",
            SourceClassification::PublicRegistry,
        ),
        make_occ(
            "node_modules/broken-pkg",
            "broken-pkg",
            "broken-pkg",
            "1.0.0",
            SourceClassification::PublicRegistry,
        ),
        make_occ(
            "node_modules/escaped-pkg",
            "escaped-pkg",
            "escaped-pkg",
            "1.0.0",
            SourceClassification::PublicRegistry,
        ),
    ];

    #[cfg(unix)]
    {
        fs::create_dir_all(root.0.join("node_modules/escaped-pkg")).unwrap();
        std::os::unix::fs::symlink(
            &outside_pkg,
            root.0.join("node_modules/escaped-pkg/package.json"),
        )
        .unwrap();
    }
    #[cfg(not(unix))]
    {
        let _ = outside_pkg;
    }

    let summary = observe_installed_npm(&root.0, &mut occurrences, "2026-12-19T00:00:00Z");
    assert_eq!(summary.different, 1);
    assert_eq!(summary.matched, 1);
    assert_eq!(
        summary.observed_lookup_keys,
        vec!["npm/lodash@4.17.20".to_string()]
    );

    let lodash_obs = occurrences[0].observation.as_ref().unwrap();
    assert_eq!(lodash_obs.status, Some(LocalObservationStatus::Different));
    assert_eq!(lodash_obs.installed_version.as_deref(), Some("4.17.20"));
    assert_eq!(
        lodash_obs.observed_lookup_key.as_deref(),
        Some("npm/lodash@4.17.20")
    );

    let missing_obs = occurrences[1].observation.as_ref().unwrap();
    assert_eq!(missing_obs.status, Some(LocalObservationStatus::NotFoundInScope));
    assert!(missing_obs
        .note
        .as_deref()
        .unwrap_or("")
        .contains("does not prove machine-wide absence"));

    let alias_obs = occurrences[2].observation.as_ref().unwrap();
    assert_eq!(alias_obs.status, Some(LocalObservationStatus::Matched));

    let broken_obs = occurrences[3].observation.as_ref().unwrap();
    assert_eq!(broken_obs.status, Some(LocalObservationStatus::Unreadable));

    #[cfg(unix)]
    {
        let escaped_obs = occurrences[4].observation.as_ref().unwrap();
        assert_eq!(escaped_obs.status, Some(LocalObservationStatus::Unreadable));
        assert!(escaped_obs
            .note
            .as_deref()
            .unwrap_or("")
            .contains("symlink_escape"));
    }

    // Prove a clean lockfile cannot hide an older installed copy during comparison.
    let empty_cov = CoverageSummary {
        scope_description: "npm/lodash".to_string(),
        denominator: 1,
        checked_count: 1,
        failed_count: 0,
        unresolved_count: 0,
        unsupported_count: 0,
        excluded_count: 0,
        stale_count: 0,
        not_requested_count: 0,
        complete: true,
        entries: vec![],
        sources: vec![],
    };
    let make_report = |occs: Vec<Occurrence>| ScanReport {
        scan: ScanMetadata {
            project_key: "p".to_string(),
            project_name: "p".to_string(),
            scope_description: "npm/lodash".to_string(),
            lockfile_hashes: Default::default(),
            parser_version: "test".to_string(),
            started_at: "t".to_string(),
            ended_at: "t".to_string(),
            mode: ScanMode::LocalOnly,
            is_sample: false,
            canceled: false,
        },
        counts: ScanCounts {
            advisory_groups: Some(0),
            distinct_affected_versions: Some(0),
            physical_occurrences: occs.len() as u64,
            logical_routes: 1,
            affected_occurrences: 0,
            affected_routes: 0,
            unknown_routes: 0,
            path_count_is_lower_bound: false,
        },
        occurrences: occs,
        edges: vec![],
        advisories: vec![],
        findings: vec![],
    };
    let cmp = compare_scans(
        "s1",
        &make_report(vec![]),
        &empty_cov,
        "s2",
        &make_report(occurrences),
        &empty_cov,
        "B",
        "C",
    );
    assert!(cmp
        .local_drift_notes
        .iter()
        .any(|n| n.contains("4.17.21") && n.contains("4.17.20")));
}

#[test]
fn missing_or_changed_identity_cannot_confirm_a_public_package() {
    let root = TempDir::new("identity");
    let mut copies = vec![make_occ("node_modules/a","a","a","1.0.0",SourceClassification::PublicRegistry)];
    root.write("node_modules/a/package.json", r#"{"version":"1.0.0"}"#);
    assert_eq!(observe_installed_npm(&root.0,&mut copies,"now").unreadable, 1);
    root.write("node_modules/a/package.json", r#"{"name":"other","version":"1.0.0"}"#);
    let summary = observe_installed_npm(&root.0,&mut copies,"now");
    assert_eq!(summary.different, 1);
    assert!(summary.observed_lookup_keys.is_empty());
}
