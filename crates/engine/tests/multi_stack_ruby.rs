use std::fs;
use std::path::PathBuf;

use philon_radar_core::{ScanMode, SourceClassification, OSV_API_DESTINATION};
use philon_radar_engine::{run_repository_scan, RepositoryScanOptions};
use philon_radar_local::CancellationFlag;

struct TempRoot(PathBuf);

impl TempRoot {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "philon_radar_{label}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn scans_mixed_rails_and_npm_project_and_isolates_malformed_ruby_lockfile() {
    let dir = TempRoot::new("mixed_ruby");
    let root = dir.0.as_path();

    fs::write(
        root.join("package.json"),
        r#"{"name":"rails-web","dependencies":{"lodash":"4.17.21"}}"#,
    )
    .unwrap();
    fs::write(
        root.join("package-lock.json"),
        r#"{"name":"rails-web","lockfileVersion":3,"packages":{"":{"name":"rails-web","dependencies":{"lodash":"4.17.21"}},"node_modules/lodash":{"version":"4.17.21"}}}"#,
    )
    .unwrap();
    fs::write(
        root.join("Gemfile.lock"),
        "GEM\n  remote: https://rubygems.org/\n  specs:\n    nokogiri (1.16.5-arm64-darwin)\n      racc (~> 1.4)\n    nokogiri (1.16.5-x86_64-linux)\n    racc (1.7.3)\n    rails (7.2.0.rc1)\n\nPLATFORMS\n  arm64-darwin\n  x86_64-linux\n\nDEPENDENCIES\n  nokogiri\n  rails\n",
    )
    .unwrap();

    let cancel = CancellationFlag::new();
    let env = run_repository_scan(RepositoryScanOptions {
        root,
        mode: ScanMode::LocalOnly,
        check_installed: false,
        destination: OSV_API_DESTINATION,
        consent_policy: None,
        lookup: None,
        storage: None,
        cancel: &cancel,
    })
    .expect("mixed scan succeeds");

    let occs = &env.payload.occurrences;
    assert!(occs.iter().any(|o| o.ecosystem == "npm" && o.canonical_name == "lodash"));
    assert!(occs.iter().any(|o| {
        o.ecosystem == "RubyGems"
            && o.canonical_name == "nokogiri"
            && o.target_platform.as_deref() == Some("arm64-darwin")
            && o.source_classification == SourceClassification::PublicRegistry
    }));
    assert!(occs.iter().any(|o| {
        o.ecosystem == "RubyGems"
            && o.canonical_name == "rails"
            && o.version.exact_value() == Some("7.2.0.rc1")
    }));

    // Corrupt Gemfile.lock MUST NOT erase npm results.
    fs::write(root.join("Gemfile.lock"), "CORRUPT_RUBY_DATA").unwrap();
    let env_bad = run_repository_scan(RepositoryScanOptions {
        root,
        mode: ScanMode::LocalOnly,
        check_installed: false,
        destination: OSV_API_DESTINATION,
        consent_policy: None,
        lookup: None,
        storage: None,
        cancel: &cancel,
    })
    .expect("scan continues despite malformed Gemfile.lock");

    assert!(env_bad.issues.iter().any(|i| i.code == "ruby_malformed_lockfile"));
    assert!(env_bad
        .payload
        .occurrences
        .iter()
        .any(|o| o.ecosystem == "npm" && o.canonical_name == "lodash"));
}
