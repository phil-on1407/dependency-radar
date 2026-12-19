use std::fs;
use std::path::PathBuf;

use philon_radar_core::{EdgeKind, SourceClassification};
use philon_radar_parsers::{parse_gemfile_lock, parse_npm_lockfile};

fn fixture(name: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/ruby")
        .join(name);
    fs::read_to_string(p).expect("read ruby fixture")
}

#[test]
fn parses_platforms_prerelease_local_engine_git_and_preserves_unknown_group() {
    let inv = parse_gemfile_lock("proj_ruby", &fixture("Gemfile.lock"), "Gemfile.lock");
    assert!(inv.issues.is_empty(), "unexpected issues: {:?}", inv.issues);

    // Distinct platform variants preserved.
    let nokogiri: Vec<_> = inv
        .occurrences
        .iter()
        .filter(|o| o.canonical_name == "nokogiri")
        .collect();
    assert_eq!(nokogiri.len(), 2);
    assert!(nokogiri.iter().any(|o| o.target_platform.as_deref() == Some("arm64-darwin")));
    assert!(nokogiri.iter().any(|o| o.target_platform.as_deref() == Some("x86_64-linux")));
    assert!(nokogiri.iter().all(|o| o.source_classification == SourceClassification::PublicRegistry));
    assert!(nokogiri.iter().all(|o| o.ecosystem == "RubyGems"));

    // Pre-release version preserved without stripping suffix.
    let rails = inv.occurrences.iter().find(|o| o.canonical_name == "rails").unwrap();
    assert_eq!(rails.version.exact_value(), Some("7.2.0.rc1"));
    assert_eq!(rails.target_platform, None);

    // Local path engine & pinned git source classified conservatively.
    let billing = inv.occurrences.iter().find(|o| o.canonical_name == "billing_engine").unwrap();
    assert_eq!(billing.source_classification, SourceClassification::LocalPath);

    let git_gem = inv.occurrences.iter().find(|o| o.canonical_name == "custom_auth").unwrap();
    assert_eq!(git_gem.source_classification, SourceClassification::Git);

    // Gemfile.lock does not encode Bundler groups — edges remain Unknown.
    assert!(inv.edges.iter().all(|e| e.kind == EdgeKind::Unknown));
}

#[test]
fn malformed_gemfile_lock_does_not_erase_npm_results() {
    let bad = parse_gemfile_lock("mixed", "NOT A VALID LOCKFILE", "Gemfile.lock");
    assert!(bad.issues.iter().any(|i| i.code == "ruby_malformed_lockfile"));
    assert!(bad.occurrences.is_empty());

    let npm = parse_npm_lockfile(
        "mixed",
        None,
        Some(r#"{"name":"web","lockfileVersion":3,"packages":{"":{"name":"web","dependencies":{"lodash":"4.17.21"}},"node_modules/lodash":{"version":"4.17.21"}}}"#),
        "package-lock.json",
    );
    assert!(npm.occurrences.iter().any(|o| o.canonical_name == "lodash"));
}
