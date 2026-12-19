use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use philon_radar_core::{
    authorize_outbound_keys, validate_advisory_destination, Advisory, AdvisoryLookup,
    ConsentDuration, LookupError, LookupKey, LookupResult, ProjectConsentPolicy, ScanMode,
    SourceFreshness, SourceStatus, OSV_API_DESTINATION,
};
use philon_radar_engine::{project_key_for_root, run_repository_scan, RepositoryScanOptions};
use philon_radar_local::CancellationFlag;
use philon_radar_storage::Storage;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempRepo(PathBuf);
impl TempRepo {
    fn new(label: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "philon_radar_scan_{label}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn write(&self, rel: &str, content: &str) {
        let p = self.0.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&p, content).unwrap();
    }
}
impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct CapturingLookup {
    captured: RefCell<Vec<String>>,
}

impl AdvisoryLookup for CapturingLookup {
    fn source_status(&self) -> SourceStatus {
        SourceStatus {
            source_id: "mock-osv".to_string(),
            display_name: "Mock Capturing OSV".to_string(),
            revision: Some("mock-1".to_string()),
            freshness: SourceFreshness::Fresh,
            updated_at: Some("2026-12-19T00:00:00Z".to_string()),
            is_sample: false,
            note: None,
        }
    }

    fn query_keys(&self, keys: &[LookupKey]) -> BTreeMap<String, LookupResult> {
        let mut out = BTreeMap::new();
        for k in keys {
            let formatted = k.formatted();
            self.captured.borrow_mut().push(formatted.clone());
            out.insert(
                formatted,
                LookupResult::Ok {
                    advisory_ids: vec![],
                },
            );
        }
        out
    }

    fn fetch_advisory(&self, id: &str) -> Result<Advisory, LookupError> {
        Err(LookupError::NotFound { id: id.to_string() })
    }

    fn retry_key(&self, key: &LookupKey) -> LookupResult {
        self.query_keys(&[key.clone()])
            .remove(&key.formatted())
            .unwrap()
    }
}

#[test]
fn local_only_scan_reports_not_checked_and_zero_egress() {
    let repo = TempRepo::new("CANARY_SECRET_PATH_local");
    repo.write("package.json", r#"{"name":"temp-app","version":"1.0.0"}"#);
    repo.write(
        "package-lock.json",
        r#"{
          "name": "temp-app",
          "lockfileVersion": 3,
          "packages": {
            "": { "name": "temp-app", "version": "1.0.0", "dependencies": { "mini-pub": "1.0.0" } },
            "node_modules/mini-pub": {
              "version": "1.0.0",
              "resolved": "https://registry.npmjs.org/mini-pub/-/mini-pub-1.0.0.tgz"
            }
          }
        }"#,
    );
    repo.write(".env", "CANARY_ENV_TOKEN=supersecret");

    let mut store = Storage::open_in_memory().unwrap();
    let capture = CapturingLookup {
        captured: RefCell::new(Vec::new()),
    };
    let cancel = CancellationFlag::new();

    let env = run_repository_scan(RepositoryScanOptions {
        root: &repo.0,
        mode: ScanMode::LocalOnly,
        check_installed: false,
        destination: OSV_API_DESTINATION,
        consent_policy: None,
        lookup: Some(&capture),
        storage: Some(&mut store),
        cancel: &cancel,
    })
    .unwrap();

    assert!(capture.captured.borrow().is_empty());
    assert_eq!(env.coverage.not_requested_count, 1);
    assert_eq!(env.payload.counts.physical_occurrences, 2);
    assert_eq!(env.payload.counts.advisory_groups, None);
    let encoded = serde_json::to_string(&env).unwrap();
    assert!(encoded.contains("Advisory data has not been checked"));
    assert!(!encoded.contains("CANARY_SECRET_PATH"));
    assert!(!encoded.contains("CANARY_ENV_TOKEN"));
    assert!(store.latest_good_scan(&env.payload.scan.project_key).unwrap().is_some());
}

#[test]
fn consent_allowlist_blocks_private_unseen_revoked_and_bad_destinations() {
    assert!(validate_advisory_destination("https://evil.example.invalid").is_err());
    assert!(validate_advisory_destination("http://api.osv.dev").is_err());
    assert!(validate_advisory_destination("https://user:pass@api.osv.dev").is_err());
    assert_eq!(
        validate_advisory_destination(OSV_API_DESTINATION).unwrap(),
        OSV_API_DESTINATION
    );

    let repo = TempRepo::new("CANARY_SECRET_PATH_consent");
    repo.write(
        "package-lock.json",
        r#"{
          "name": "consent-app",
          "lockfileVersion": 3,
          "packages": {
            "": {
              "name": "consent-app",
              "version": "1.0.0",
              "dependencies": {
                "approved-pub": "1.0.0",
                "unseen-pub": "2.0.0",
                "@private-canary/secret-pkg": "1.0.0"
              }
            },
            "node_modules/approved-pub": {
              "version": "1.0.0",
              "resolved": "https://registry.npmjs.org/approved-pub/-/1.0.0.tgz"
            },
            "node_modules/unseen-pub": {
              "version": "2.0.0",
              "resolved": "https://registry.npmjs.org/unseen-pub/-/2.0.0.tgz"
            },
            "node_modules/@private-canary/secret-pkg": {
              "version": "1.0.0",
              "resolved": "https://npm.corp.internal/secret-pkg-1.0.0.tgz"
            }
          }
        }"#,
    );
    repo.write(".env", "CANARY_ENV_TOKEN=do-not-leak");

    let project_key = project_key_for_root(&repo.0).unwrap();
    let mut approved = BTreeSet::new();
    approved.insert("npm/approved-pub@1.0.0".to_string());
    let mut policy = ProjectConsentPolicy {
        project_key,
        destination: OSV_API_DESTINATION.to_string(),
        duration: ConsentDuration::Remembered,
        approved_keys: approved,
        revoked: false,
    };

    let capture = CapturingLookup {
        captured: RefCell::new(Vec::new()),
    };
    let cancel = CancellationFlag::new();

    let env = run_repository_scan(RepositoryScanOptions {
        root: &repo.0,
        mode: ScanMode::AuthorizedOnline,
        check_installed: false,
        destination: OSV_API_DESTINATION,
        consent_policy: Some(&policy),
        lookup: Some(&capture),
        storage: None,
        cancel: &cancel,
    })
    .unwrap();

    // ONLY the explicitly approved public tuple leaves the device!
    assert_eq!(*capture.captured.borrow(), vec!["npm/approved-pub@1.0.0".to_string()]);
    assert_eq!(env.coverage.checked_count, 1);
    assert_eq!(env.coverage.unresolved_count, 1);
    assert_eq!(env.coverage.excluded_count, 1);
    assert!(!env.coverage.complete);

    let sent = capture.captured.borrow().join(",");
    assert!(!sent.contains("private-canary"));
    assert!(!sent.contains("unseen-pub"));
    assert!(!sent.contains("CANARY_SECRET_PATH"));
    assert!(!sent.contains("CANARY_ENV_TOKEN"));

    // After revocation, ZERO requests are allowed.
    policy.revoke();
    let capture_after = CapturingLookup {
        captured: RefCell::new(Vec::new()),
    };
    let decision = authorize_outbound_keys(OSV_API_DESTINATION, &env.payload.occurrences, Some(&policy)).unwrap();
    assert!(decision.revoked);
    assert!(decision.authorized_keys.is_empty());

    let _ = run_repository_scan(RepositoryScanOptions {
        root: &repo.0,
        mode: ScanMode::AuthorizedOnline,
        check_installed: false,
        destination: OSV_API_DESTINATION,
        consent_policy: Some(&policy),
        lookup: Some(&capture_after),
        storage: None,
        cancel: &cancel,
    })
    .unwrap();
    assert!(capture_after.captured.borrow().is_empty());
}
