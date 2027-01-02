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

#[derive(Default)]
struct CapturingLookup {
    with_hits: bool,
    partial: bool,
    missing_detail: bool,
    details: RefCell<Vec<String>>,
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
            if self.with_hits {
                let advisory_ids = if !self.partial || k.canonical_name == "a" { vec!["ADV".into()] } else { vec![] };
                let response = if self.partial && k.exact_version == "1.0.0" {
                    LookupResult::Partial { advisory_ids, reason: "Page failed".into(), retryable: true }
                } else {
                    LookupResult::Ok { advisory_ids }
                };
                out.insert(formatted, response);
                continue;
            }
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
        self.details.borrow_mut().push(id.into());
        if self.with_hits && !self.missing_detail {
            return Ok(serde_json::from_value(serde_json::json!({
                "id":id, "source":"osv", "aliases":[], "summary":"test", "affected":[],
                "severities":[], "references":[], "provenance":{
                    "sourceId":"mock-osv","revision":"1","isSample":false,"freshness":"fresh"
                }
            })).unwrap());
        }
        Err(LookupError::NotFound { id: id.to_string() })
    }

    fn retry_key(&self, key: &LookupKey) -> LookupResult {
        self.query_keys(std::slice::from_ref(key))
            .remove(&key.formatted())
            .unwrap()
    }
}

#[test]
fn removing_reviewed_generations_survives_restart_and_preserves_other_feeds() {
    use philon_radar_engine::offline::{Index, preview, BUDGET};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("feeds.sqlite3");
    let mut db = Index::open(&path).unwrap();
    let now = chrono::DateTime::parse_from_rfc3339("2026-12-19T00:00:00Z").unwrap().timestamp();
    let mut add = |eco: &str, id: &str| {
        let data = serde_json::to_vec(&serde_json::json!({
            "source":"OSV","ecosystem":eco,"generated":"2026-12-18T00:00:00Z",
            "license":"Synthetic","complete":true,"records":[{
                "id":id,"modified":"2026-12-18T00:00:00Z",
                "affected":[{"package":{"name":"mini-util","ecosystem":eco},"versions":["1.2.3"]}]
            }]
        })).unwrap();
        let digest = preview(&data,now).unwrap().sha256;
        db.import(&data,&digest,now,BUDGET,&CancellationFlag::new()).unwrap();
        digest
    };
    let old = add("npm","GHSA-0000-0000-0001");
    let ruby = add("RubyGems","GHSA-0000-0000-0002");
    let new = add("npm","GHSA-0000-0000-0003");
    assert!(db.remove_ecosystem("npm",std::slice::from_ref(&old),now).is_err());
    assert!(db.remove_ecosystem("",&[],now).is_err());
    assert_eq!(db.history(now).unwrap().len(),3);
    db.remove_ecosystem("npm",&[new,old],now).unwrap();
    drop(db);
    let history = Index::open(&path).unwrap().history(now).unwrap();
    assert_eq!(history.len(),1);
    assert_eq!(history[0].sha256,ruby);
    assert!(history[0].active);
}

#[test]
fn offline_index_rejects_a_second_client_before_any_query() {
    let repo = TempRepo::new("CANARY_SECRET_PATH_index");
    let capture = CapturingLookup::default();
    let index = tempfile::tempdir().unwrap();
    let result = philon_radar_engine::scan::scan_with_index(RepositoryScanOptions {
        root: &repo.0,
        mode: ScanMode::OfflineIndex,
        check_installed: false,
        destination: OSV_API_DESTINATION,
        consent_policy: None,
        lookup: Some(&capture),
        storage: None,
        cancel: &CancellationFlag::new(),
    }, &index.path().join("osv.sqlite3"));
    assert!(result.unwrap_err().to_string().contains("without a second source"));
    assert!(capture.captured.borrow().is_empty());
    assert!(capture.details.borrow().is_empty());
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
    let capture = CapturingLookup::default();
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

    let capture = CapturingLookup::default();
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
    let capture_after = CapturingLookup::default();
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

#[test]
fn pnpm_requires_consent_for_the_scoped_public_key_across_both_peer_contexts() {
    let repo = TempRepo::new("pnpm-consent");
    repo.write("pnpm-lock.yaml", include_str!("../../../fixtures/pnpm/pnpm-lock.yaml"));
    let capture = CapturingLookup::default();
    let mut policy = ProjectConsentPolicy {
        project_key: project_key_for_root(&repo.0).unwrap(),
        destination: OSV_API_DESTINATION.into(),
        duration: ConsentDuration::OneTime,
        approved_keys: BTreeSet::from(["npm/@demo/widget@2.0.0".into(), "npm/host@2.0.0".into()]),
        revoked: false,
    };
    let scan = |mode, consent_policy: Option<&ProjectConsentPolicy>| {
        run_repository_scan(RepositoryScanOptions {
            root: &repo.0, mode, check_installed: false,
            destination: OSV_API_DESTINATION, consent_policy, lookup: Some(&capture),
            storage: None, cancel: &CancellationFlag::new(),
        }).unwrap()
    };
    let local = scan(ScanMode::LocalOnly, Some(&policy));
    assert!(local.coverage.complete);
    let pending = scan(ScanMode::AuthorizedOnline, None);
    let key = pending.coverage.entries.iter().find(|e| e.package_name == "@demo/widget").unwrap();
    assert_eq!(key.version.as_deref(), Some("2.0.0"));
    assert!(!pending.coverage.complete);
    assert!(capture.captured.borrow().is_empty());
    let approved = scan(ScanMode::AuthorizedOnline, Some(&policy));
    assert_eq!(approved.coverage.checked_count, 1);
    assert_eq!(approved.coverage.excluded_count, 3);
    policy.revoke();
    assert!(!scan(ScanMode::AuthorizedOnline, Some(&policy)).coverage.complete);
    assert_eq!(*capture.captured.borrow(), ["npm/@demo/widget@2.0.0"]);
}

#[test]
fn progress_comes_from_the_selected_files_and_cancellation_preserves_history() {
    use philon_radar_core::{EnvelopeStatus, ProgressStage};
    use philon_radar_engine::scan::scan_with_progress;
    let repo=TempRepo::new("progress");
    repo.write("package-lock.json",r#"{"lockfileVersion":3,"packages":{"":{"dependencies":{"picked":"1.0.0"}},"node_modules/picked":{"version":"1.0.0"}}}"#);
    let mut store=Storage::open_in_memory().unwrap();
    let cancel=CancellationFlag::new();
    let mut events=Vec::new();
    let mut run=|stop:bool| scan_with_progress(RepositoryScanOptions{
        root:&repo.0,mode:ScanMode::LocalOnly,check_installed:false,destination:OSV_API_DESTINATION,
        consent_policy:None,lookup:None,storage:Some(&mut store),cancel:&cancel,
    },None,|event|{
        if stop && event.stage==ProgressStage::Parsing{cancel.cancel()}
        events.push(event);
    }).unwrap();
    let first=run(false);
    repo.write("package-lock.json",r#"{"lockfileVersion":3,"packages":{"":{"dependencies":{"picked":"2.0.0"}},"node_modules/picked":{"version":"2.0.0"}}}"#);
    let second=run(false);
    let canceled=run(true);
    assert_eq!(canceled.status,EnvelopeStatus::Canceled);
    assert_eq!(store.latest_good_scan(&second.payload.scan.project_key).unwrap().unwrap().scan_id,second.scan_id);
    assert_ne!(first.payload.scan.lockfile_hashes,second.payload.scan.lockfile_hashes);
    assert!(!second.payload.scan.is_sample);
    assert!(second.payload.occurrences.iter().any(|o|o.canonical_name=="picked"&&o.version.exact_value()==Some("2.0.0")));
    let current:Vec<_>=events.iter().filter(|e|e.scan_id==second.scan_id).collect();
    assert!(current.windows(2).all(|w|w[0].sequence<w[1].sequence));
    assert_eq!(current[0].stage,ProgressStage::Discovering);
    assert!(current.iter().any(|e|e.stage==ProgressStage::Parsing&&e.completed==1&&e.total==Some(1)));
    assert!(!current.iter().any(|e|e.stage==ProgressStage::QueryingAdvisories));
    assert_eq!(current.last().unwrap().stage,ProgressStage::Completed);
    assert_eq!(events.last().unwrap().stage,ProgressStage::Canceled);
}

#[test]
fn unresolved_references_do_not_inflate_advisory_query_totals() {
    let repo = TempRepo::new("inventory-gap");
    repo.write("pnpm-lock.yaml", "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      lib: {specifier: 'workspace:*', version: 'link:missing'}");
    let env = run_repository_scan(RepositoryScanOptions {
        root: &repo.0, mode: ScanMode::AuthorizedOnline, check_installed: true,
        destination: OSV_API_DESTINATION, consent_policy: None, lookup: None,
        storage: None, cancel: &CancellationFlag::new(),
    }).unwrap();
    assert_eq!(env.coverage.unresolved_count,1);
    assert_eq!(env.coverage.denominator,0);
    assert!(!env.coverage.complete);
}

#[test]
fn partial_pages_keep_known_hits_and_share_details_across_versions() {
    let repo = TempRepo::new("pagination");
    repo.write("package-lock.json", r#"{
      "name":"app","lockfileVersion":3,"packages":{
        "":{"name":"app","version":"1.0.0","dependencies":{"a":"1.0.0","b":"2.0.0"}},
        "node_modules/a":{"version":"1.0.0","resolved":"https://registry.npmjs.org/a/-/a-1.0.0.tgz"},
        "node_modules/b":{"version":"2.0.0","resolved":"https://registry.npmjs.org/b/-/b-2.0.0.tgz",
            "dependencies":{"a":"2.0.0"}},
        "node_modules/b/node_modules/a":{"version":"2.0.0","resolved":"https://registry.npmjs.org/a/-/a-2.0.0.tgz"}
      }
    }"#);
    let policy = ProjectConsentPolicy {
        project_key: project_key_for_root(&repo.0).unwrap(),
        destination: OSV_API_DESTINATION.into(),
        duration: ConsentDuration::Remembered,
        approved_keys: ["npm/a@1.0.0","npm/a@2.0.0","npm/b@2.0.0"].map(String::from).into(),
        revoked: false,
    };
    repo.write("node_modules/a/package.json", r#"{"name":"a","version":"0.9.0"}"#);
    let lookup = CapturingLookup { with_hits:true, partial:true, ..Default::default() };
    let env = run_repository_scan(RepositoryScanOptions {
        root: &repo.0, mode: ScanMode::AuthorizedOnline, check_installed: true,
        destination: OSV_API_DESTINATION, consent_policy: Some(&policy), lookup: Some(&lookup),
        storage: None, cancel: &CancellationFlag::new(),
    }).unwrap();
    assert_eq!(env.payload.findings[0].local_installation_state,
        philon_radar_core::LocalInstallationState::DriftDetected);
    assert!(!lookup.captured.borrow().iter().any(|key| key.contains("0.9.0")));
    assert_eq!(*lookup.details.borrow(), ["ADV"]);
    assert_eq!(env.payload.findings[0].affected_versions, ["1.0.0", "2.0.0"]);
    assert_eq!(env.coverage.failed_count, 1);
    assert_eq!(env.coverage.checked_count, 2);
    assert!(!env.coverage.complete);
}

#[test]
fn version_counts_use_package_identity_and_pending_details_do_not_confirm_routes() {
    let repo = TempRepo::new("counts");
    repo.write("package-lock.json", r#"{
      "name":"app","lockfileVersion":3,"packages":{
        "":{"name":"app","version":"1.0.0","dependencies":{"a":"1.0.0","b":"1.0.0"}},
        "node_modules/a":{"version":"1.0.0","resolved":"https://registry.npmjs.org/a/-/a-1.0.0.tgz"},
        "node_modules/b":{"version":"1.0.0","resolved":"https://registry.npmjs.org/b/-/b-1.0.0.tgz"}
      }
    }"#);
    let policy = ProjectConsentPolicy {
        project_key: project_key_for_root(&repo.0).unwrap(),
        destination: OSV_API_DESTINATION.into(),
        duration: ConsentDuration::Remembered,
        approved_keys: ["npm/a@1.0.0","npm/b@1.0.0"].map(String::from).into(),
        revoked: false,
    };
    let run = |missing_detail| {
        let lookup = CapturingLookup { with_hits:true, missing_detail, ..Default::default() };
        run_repository_scan(RepositoryScanOptions {
            root:&repo.0, mode:ScanMode::AuthorizedOnline, check_installed:false,
            destination:OSV_API_DESTINATION, consent_policy:Some(&policy), lookup:Some(&lookup),
            storage:None, cancel:&CancellationFlag::new(),
        }).unwrap()
    };
    let complete = run(false);
    assert_eq!(complete.payload.counts.distinct_affected_versions, Some(2));
    let pending = run(true);
    assert_eq!(pending.coverage.failed_count, 2);
    assert_eq!(pending.payload.findings.len(), 2);
    assert_eq!(pending.payload.counts.affected_occurrences, 0);
    assert_eq!(pending.payload.counts.affected_routes, 0);
    assert_eq!(pending.payload.counts.unknown_routes, 2);
    assert!(pending.payload.findings.iter().all(|f| f.affected_paths.is_empty() && !f.unknown_paths.is_empty()));
}

#[test]
fn excludes_example_and_fixture_projects_from_parent_scan_and_consent() {
    let repo=TempRepo::new("scope");
    let lock=include_str!("../../../fixtures/npm/v2-no-double-count/package-lock.json");
    repo.write("web/package-lock.json",lock);
    for name in ["fixtures","examples","dist-local"] {
        repo.write(&format!("{name}/package-lock.json"),&lock.replace("mini-util","unrelated"));
    }
    let scan=|root:&std::path::Path|run_repository_scan(RepositoryScanOptions {
        root,mode:ScanMode::AuthorizedOnline,check_installed:false,destination:OSV_API_DESTINATION,
        consent_policy:None,lookup:None,storage:None,cancel:&CancellationFlag::new(),
    }).unwrap();
    let root=scan(&repo.0);
    assert_eq!(root.payload.scan.lockfile_hashes.len(),1);
    assert_eq!(root.coverage.denominator,1);
    assert!(root.issues.iter().any(|i|i.code=="outside_project_scope"));
    assert!(!root.payload.occurrences.iter().any(|o|o.canonical_name=="unrelated"));
    let selected=scan(&repo.0.join("examples"));
    assert!(selected.payload.occurrences.iter().any(|o|o.canonical_name=="unrelated"));
}

#[test]
fn preparing_and_selecting_a_source_precedes_any_lookup_or_snapshot() {
    use philon_radar_engine::scan::PreparedProject;
    let repo=TempRepo::new("prepare");
    repo.write("package-lock.json",include_str!("../../../fixtures/npm/v2-no-double-count/package-lock.json"));
    let cancel=CancellationFlag::new();
    let mut storage=Storage::open_in_memory().unwrap();
    let capture=CapturingLookup::default();
    let prepared=PreparedProject::read(&repo.0,None,&cancel,|_,_,_,_|{}).unwrap();
    let key=prepared.key.clone();
    let public=prepared.outbound().unwrap().candidate_public_keys;
    assert_eq!(public,["npm/mini-util@1.2.3"]);
    assert!(storage.latest_good_scan(&key).unwrap().is_none());
    assert!(capture.captured.borrow().is_empty());
    let policy=ProjectConsentPolicy{project_key:key.clone(),destination:OSV_API_DESTINATION.into(),
        duration:ConsentDuration::Remembered,approved_keys:public.into_iter().collect(),revoked:false};
    let result=prepared.scan(RepositoryScanOptions{root:&repo.0,mode:ScanMode::AuthorizedOnline,
        check_installed:false,destination:OSV_API_DESTINATION,consent_policy:Some(&policy),lookup:Some(&capture),
        storage:Some(&mut storage),cancel:&cancel},None,|_|{}).unwrap();
    assert_eq!(result.coverage.checked_count,1);
    assert_eq!(*capture.captured.borrow(),["npm/mini-util@1.2.3"]);
    assert_eq!(storage.latest_good_scan(&key).unwrap().unwrap().scan_id,result.scan_id);
}

#[test]
fn cancel_under_load_stops_before_the_next_stage_without_persistence() {
    use philon_radar_core::{EnvelopeStatus, ProgressStage};
    use philon_radar_engine::scan::scan_with_progress;
    use std::time::Instant;
    let repo = TempRepo::new("cancel_5000");
    let mut packages = serde_json::json!({"":{"dependencies":{}}});
    for n in 0..5_000 {
        let name = format!("pkg-{n}");
        packages[""]["dependencies"][&name] = "1.0.0".into();
        packages[format!("node_modules/{name}")] = serde_json::json!({"version":"1.0.0"});
    }
    let contents = serde_json::json!({"lockfileVersion":3,"packages":packages}).to_string();
    repo.write("package-lock.json", &contents);
    for stage in [ProgressStage::Resolving, ProgressStage::Analyzing] {
        let cancel = CancellationFlag::new();
        let mut stopped = None;
        let mut last = None;
        let result = scan_with_progress(RepositoryScanOptions {
            root: &repo.0, mode: ScanMode::LocalOnly, check_installed: false,
            destination: OSV_API_DESTINATION, consent_policy: None, lookup: None,
            storage: None, cancel: &cancel,
        }, None, |event| {
            if stopped.is_some() { assert_eq!(event.stage, ProgressStage::Canceled); }
            if event.stage == stage {
                assert!(event.completed >= 5_000);
                stopped = Some(Instant::now());
                cancel.cancel();
            }
            last = Some(event.stage);
        }).unwrap();
        eprintln!("5000 dependencies, cancellation after {stage:?} in {:?}", stopped.unwrap().elapsed());
        assert_eq!(last, Some(ProgressStage::Canceled));
        assert_eq!(result.status, EnvelopeStatus::Canceled);
    }
    assert_eq!(fs::read_to_string(repo.0.join("package-lock.json")).unwrap(), contents);
}

#[test]
fn pylock_sends_only_approved_public_artifacts() {
    let repo = TempRepo::new("pylock");
    let data = format!("{}{}", include_str!("../../../fixtures/python/pylock/pylock.toml"), r#"
[[packages]]
name="private"
version="1.0"
index="https://CANARY.invalid/simple/"
sdist={url="https://files.pythonhosted.org/packages/private.tar.gz"}
dependencies=[]
[[packages]]
name="mixed"
version="1.0"
index="https://pypi.org/simple"
wheels=[{url="https://files.pythonhosted.org/packages/mixed.whl"}, {path="CANARY.whl"}]
dependencies=[]
[[packages]]
name="direct"
version="1.0"
archive={url="https://CANARY.invalid/a.zip"}
dependencies=[]
[[packages]]
name="source"
vcs={type="git",url="https://CANARY.invalid/repo",commit-id="CANARY"}
dependencies=[]
[[packages]]
name="lookalike"
version="1.0"
sdist={url="https://files.pythonhosted.org.CANARY/packages/a.tar.gz"}
dependencies=[]
"#);
    repo.write("sub/pylock.build.toml", &data);
    let capture = CapturingLookup::default();
    let mut policy = ProjectConsentPolicy {
        project_key: project_key_for_root(&repo.0).unwrap(),
        destination: OSV_API_DESTINATION.into(),
        duration: ConsentDuration::OneTime,
        approved_keys: ["app-lib@2.0", "private@1.0", "mixed@1.0", "direct@1.0", "lookalike@1.0"]
            .map(|k| format!("PyPI/{k}")).into(),
        revoked: false,
    };
    let scan = |mode, consent_policy: Option<&ProjectConsentPolicy>| {
        run_repository_scan(RepositoryScanOptions {
            root: &repo.0, mode, check_installed: false,
            destination: OSV_API_DESTINATION, consent_policy, lookup: Some(&capture),
            storage: None, cancel: &CancellationFlag::new(),
        }).unwrap()
    };
    let local = scan(ScanMode::LocalOnly, Some(&policy));
    assert_eq!(local.payload.occurrences.len(), 7);
    assert!(!serde_json::to_string(&local).unwrap().contains("CANARY"));
    assert!(!scan(ScanMode::AuthorizedOnline, None).coverage.complete);
    assert!(capture.captured.borrow().is_empty());
    assert_eq!(scan(ScanMode::AuthorizedOnline, Some(&policy)).coverage.checked_count, 1);
    policy.revoke();
    assert!(!scan(ScanMode::AuthorizedOnline, Some(&policy)).coverage.complete);
    assert_eq!(*capture.captured.borrow(), ["PyPI/app-lib@2.0"]);
    assert_eq!(fs::read_to_string(repo.0.join("sub/pylock.build.toml")).unwrap(), data);
}
