//! Project-scoped, revocable OSV transport for explicit portfolio refreshes.
use philon_radar_advisory::{
    resolve_with_cache, BatchKeyStatus, CachePolicy, CachedKeyOutcome, DetailFetchOutcome,
    HttpRequest, HttpResponse, HttpTransport, OsvBatchClient, OsvDetailClient, RefreshMode,
    TransportError, UreqHttpTransport,
};
use philon_radar_core::{
    Advisory, AdvisoryLookup, LookupError, LookupKey, LookupResult, ProjectConsentPolicy,
    SourceFreshness, SourceStatus,
};
use philon_radar_local::CancellationFlag;
use philon_radar_storage::Storage;
use std::{collections::BTreeMap, path::Path};

use philon_radar_storage::CachedAdvisoryEntry;
use std::sync::Mutex;

#[derive(Default)]
struct Evidence {
    oldest: Option<String>,
    historical: BTreeMap<String, String>,
    cached: usize,
    details: BTreeMap<String, Option<String>>,
}

pub struct Live<'a> {
    db: Option<&'a Path>,
    policy: &'a ProjectConsentPolicy,
    cancel: &'a CancellationFlag,
    force: bool,
    current: Box<dyn Fn() -> bool + Send + Sync + 'a>,
    transport: Box<dyn HttpTransport + 'a>,
    evidence: Mutex<Evidence>,
}

impl<'a> Live<'a> {
    pub fn external(
        root: &'a Path,
        file: Option<&'a Path>,
        db: Option<&'a Path>,
        policy: &'a ProjectConsentPolicy,
        cancel: &'a CancellationFlag,
        force: bool,
    ) -> Self {
        Self::new(db, policy, cancel, force, move || {
            file.is_none_or(|path| {
                crate::load_external_consent_file(root, path, &policy.project_key)
                    .ok()
                    .as_ref()
                    == Some(policy)
            })
        })
    }
    pub fn saved(
        db: &'a Path,
        policy: &'a ProjectConsentPolicy,
        cancel: &'a CancellationFlag,
        force: bool,
    ) -> Self {
        Self::new(Some(db), policy, cancel, force, move || {
            Storage::open(db)
                .ok()
                .and_then(|s| crate::portfolio::consent(&s, &policy.project_key))
                .as_ref()
                == Some(policy)
        })
    }
    fn new(
        db: Option<&'a Path>,
        policy: &'a ProjectConsentPolicy,
        cancel: &'a CancellationFlag,
        force: bool,
        current: impl Fn() -> bool + Send + Sync + 'a,
    ) -> Self {
        Self {
            db,
            policy,
            cancel,
            force,
            current: Box::new(current),
            transport: Box::new(UreqHttpTransport::default()),
            evidence: Mutex::default(),
        }
    }
    fn allowed(&self) -> bool {
        !self.cancel.is_canceled()
            && !self.policy.revoked
            && self.policy.destination == philon_radar_core::OSV_API_DESTINATION
            && (self.current)()
    }
    fn cache(&self) -> Option<Storage> {
        self.db.and_then(|db| Storage::open(db).ok())
    }
}
impl HttpTransport for Live<'_> {
    fn send(&self, req: &HttpRequest) -> Result<HttpResponse, TransportError> {
        if !self.allowed() {
            return Err(TransportError::Network(
                "Permission expired or revoked.".into(),
            ));
        }
        self.transport.send(req)
    }
}
impl AdvisoryLookup for Live<'_> {
    fn source_status(&self) -> SourceStatus {
        let evidence = self.evidence.lock().unwrap();
        SourceStatus {
            source_id: "osv".into(),
            display_name: "OSV".into(),
            revision: None,
            freshness: SourceFreshness::Fresh,
            updated_at: evidence
                .oldest
                .clone()
                .or_else(|| Some(chrono::Utc::now().to_rfc3339())),
            is_sample: false,
            note: (evidence.cached > 0).then(|| {
                format!(
                    "{} public lookups reused from the 24-hour cache.",
                    evidence.cached
                )
            }),
        }
    }
    fn last_known(&self, key: &str) -> Option<String> {
        self.evidence.lock().unwrap().historical.get(key).cloned()
    }
    fn query_keys(&self, keys: &[LookupKey]) -> BTreeMap<String, LookupResult> {
        if !self.allowed()
            || keys
                .iter()
                .any(|k| !self.policy.approved_keys.contains(&k.formatted()))
        {
            return BTreeMap::new();
        }
        let Some(mut store) = self.cache() else {
            return self.batch(keys);
        };
        let mode = if self.force {
            RefreshMode::ForceRefresh
        } else {
            RefreshMode::UseCache
        };
        let policy = CachePolicy {
            source_id: format!("osv:{}", self.policy.project_key),
            parser_version: "public-tuple-v1".into(),
            ..Default::default()
        };
        let results = resolve_with_cache(
            &mut store,
            &philon_radar_core::SystemClock,
            &policy,
            mode,
            keys,
            Some(&OsvBatchClient::osv_default(self)),
            self.cancel,
        );
        if !self.allowed() {
            return BTreeMap::new();
        }
        let mut meta = self.evidence.lock().unwrap();
        *meta = Evidence::default();
        results
            .into_iter()
            .map(|(key, outcome)| {
                let result = match outcome {
                    CachedKeyOutcome::Fresh {
                        hits,
                        fetched_at,
                        from_cache,
                    } => {
                        if from_cache {
                            meta.cached += 1;
                        }
                        if meta.oldest.as_ref().is_none_or(|date| date > &fetched_at) {
                            meta.oldest = Some(fetched_at);
                        }
                        for hit in &hits {
                            let revision = if from_cache {
                                hit.modified.clone()
                            } else {
                                None
                            };
                            meta.details
                                .entry(hit.id.clone())
                                .and_modify(|v| {
                                    if *v != revision {
                                        *v = None;
                                    }
                                })
                                .or_insert(revision);
                        }
                        LookupResult::Ok {
                            advisory_ids: hits.into_iter().map(|h| h.id).collect(),
                        }
                    }
                    CachedKeyOutcome::Failed {
                        last_known_hits,
                        partial_hits,
                        retryable,
                        ..
                    } => {
                        if !last_known_hits.is_empty() {
                            meta.historical.insert(
                                key.clone(),
                                last_known_hits
                                    .into_iter()
                                    .map(|h| h.id)
                                    .collect::<Vec<_>>()
                                    .join(", "),
                            );
                        }
                        LookupResult::Partial {
                            advisory_ids: partial_hits.into_iter().map(|h| h.id).collect(),
                            reason: "Incomplete OSV response. Check missing versions again.".into(),
                            retryable,
                        }
                    }
                    _ => LookupResult::Failed {
                        reason: "Advisory data is stale or unavailable.".into(),
                        retryable: true,
                    },
                };
                (key, result)
            })
            .collect()
    }
    fn fetch_advisory(&self, id: &str) -> Result<Advisory, LookupError> {
        let missing = || LookupError::NotFound { id: id.into() };
        if !self.allowed() {
            return Err(missing());
        }
        let mut db = self.cache();
        let revision = self
            .evidence
            .lock()
            .unwrap()
            .details
            .get(id)
            .cloned()
            .flatten();
        if let (Some(store), Some(modified)) = (&db, revision) {
            if let Ok(Some(entry)) = store.get_cached_advisory(id, "osv-details-v1") {
                if let Ok(advisory) = serde_json::from_str::<Advisory>(&entry.payload_json) {
                    if advisory.id == id && advisory.modified.as_ref() == Some(&modified) {
                        return Ok(advisory);
                    }
                }
            }
        }
        match OsvDetailClient::osv_default(self).fetch_advisory(id) {
            DetailFetchOutcome::Found(r) if r.advisory.id == id && self.allowed() => {
                if let (Some(store), Ok(payload_json)) =
                    (&mut db, serde_json::to_string(&r.advisory))
                {
                    let _ = store.put_cached_advisory(&CachedAdvisoryEntry {
                        cache_key: id.into(),
                        source_id: "osv-details-v1".into(),
                        status: "ok".into(),
                        payload_json,
                        source_modified: r.advisory.modified.clone(),
                        fetched_at: chrono::Utc::now().to_rfc3339(),
                    });
                }
                Ok(r.advisory)
            }
            _ => Err(missing()),
        }
    }
    fn retry_key(&self, key: &LookupKey) -> LookupResult {
        self.query_keys(std::slice::from_ref(key))
            .remove(&key.formatted())
            .unwrap_or(LookupResult::Failed {
                reason: "Lookup unavailable.".into(),
                retryable: true,
            })
    }
}

impl Live<'_> {
    /// One-time approval extends only this reviewed batch. The existing grant
    /// for each locked version is checked again by send on every page.
    pub fn recheck_targets(
        &self,
        plan: &philon_radar_core::planner::PackageReview,
        reviewed: &[String],
    ) -> Result<BTreeMap<String, LookupResult>, String> {
        let keys = plan.approved_targets(reviewed)?;
        for row in plan
            .releases
            .iter()
            .filter(|r| r.public && r.target.is_some())
        {
            let locked = LookupKey::new(&plan.ecosystem, &plan.package, &row.current);
            if !self.policy.approved_keys.contains(&locked.formatted()) {
                return Err("Review the locked versions and rescan first.".into());
            }
        }
        Ok(self.batch(&keys))
    }

    fn batch(&self, keys: &[LookupKey]) -> BTreeMap<String, LookupResult> {
        OsvBatchClient::osv_default(self)
            .query_batch(keys, self.cancel)
            .by_key
            .into_iter()
            .map(|(key, v)| {
                let result = match v {
                    BatchKeyStatus::Complete { hits } => LookupResult::Ok {
                        advisory_ids: hits.into_iter().map(|h| h.id).collect(),
                    },
                    BatchKeyStatus::Incomplete {
                        partial_hits,
                        retryable,
                        ..
                    } => LookupResult::Partial {
                        advisory_ids: partial_hits.into_iter().map(|hit| hit.id).collect(),
                        reason: "Incomplete OSV response. Additional matches may be missing."
                            .into(),
                        retryable,
                    },
                    BatchKeyStatus::Canceled { .. } => LookupResult::Failed {
                        reason: "Incomplete OSV response.".into(),
                        retryable: true,
                    },
                };
                (key, result)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{project_key_for_root, run_repository_scan, RepositoryScanOptions};
    use philon_radar_core::{ScanMode, OSV_API_DESTINATION};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn file_consent_is_rechecked_after_revocation() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("policy.json");
        let root = temp.path().join("repo");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(&file, r#"{"approvedKeys":["npm/a@1.0.0","npm/b@1.0.0"]}"#).unwrap();
        let policy = crate::load_external_consent_file(&root, &file, "key").unwrap();
        let cancel = CancellationFlag::new();
        let calls = AtomicUsize::new(0);
        let mut live = Live::external(&root, Some(&file), None, &policy, &cancel, false);
        live.transport = Box::new(Replay(&calls));
        let keys = [
            LookupKey::new("npm", "a", "1.0.0"),
            LookupKey::new("npm", "b", "1.0.0"),
        ];
        assert!(
            matches!(live.query_keys(&keys).get("npm/a@1.0.0"),Some(LookupResult::Ok{advisory_ids}) if advisory_ids.len()==1)
        );
        std::fs::write(&file, r#"{"revoked":true}"#).unwrap();
        assert!(live.fetch_advisory("GHSA-test-1234").is_err());
        assert!(live.query_keys(&keys).is_empty());
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
    struct Replay<'a>(&'a AtomicUsize);
    impl HttpTransport for Replay<'_> {
        fn send(&self, req: &HttpRequest) -> Result<HttpResponse, TransportError> {
            let n = self.0.fetch_add(1, Ordering::SeqCst);
            let body = match (n, req.method.as_str()) {
                (0 | 2, "POST") => {
                    r#"{"results":[{"vulns":[{"id":"GHSA-test-1234","modified":"2026-02-01T00:00:00Z"}]},{}]}"#
                }
                (1 | 3, "GET") => {
                    r#"{"id":"GHSA-test-1234","modified":"2026-02-01T00:00:00Z","summary":"test"}"#
                }
                _ => {
                    return Ok(HttpResponse {
                        status: 400,
                        body: vec![],
                        retry_after_secs: None,
                    })
                }
            };
            Ok(HttpResponse {
                status: 200,
                body: body.as_bytes().to_vec(),
                retry_after_secs: None,
            })
        }
    }
    #[test]
    fn approved_scans_reuse_hits_misses_and_details_but_never_failed_refreshes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("app");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("package-lock.json"),r#"{"name":"app","lockfileVersion":3,"packages":{
            "":{"name":"app","dependencies":{"a":"1.0.0","b":"1.0.0"}},
            "node_modules/a":{"version":"1.0.0","resolved":"https://registry.npmjs.org/a/-/a-1.0.0.tgz"},
            "node_modules/b":{"version":"1.0.0","resolved":"https://registry.npmjs.org/b/-/b-1.0.0.tgz"}}}"#).unwrap();
        let db = temp.path().join("db.sqlite3");
        let mut store = Storage::open(&db).unwrap();
        let key = project_key_for_root(&root).unwrap();
        store
            .upsert_project(&key, "app", root.to_str().unwrap())
            .unwrap();
        store
            .save_consent_policy(
                &key,
                OSV_API_DESTINATION,
                "remembered",
                &["npm/a@1.0.0".into(), "npm/b@1.0.0".into()].into(),
            )
            .unwrap();
        let policy = crate::portfolio::consent(&store, &key).unwrap();
        let calls = AtomicUsize::new(0);
        let cancel = CancellationFlag::new();
        let run = |force| {
            let mut live = Live::saved(&db, &policy, &cancel, force);
            live.transport = Box::new(Replay(&calls));
            run_repository_scan(RepositoryScanOptions {
                root: &root,
                mode: ScanMode::AuthorizedOnline,
                check_installed: false,
                destination: OSV_API_DESTINATION,
                consent_policy: Some(&policy),
                lookup: Some(&live),
                storage: None,
                cancel: &cancel,
            })
            .unwrap()
        };
        let first = run(false);
        assert_eq!(first.coverage.checked_count, 2);
        assert_eq!(first.payload.findings.len(), 1);
        let repeat = run(false);
        assert!(repeat.coverage.sources[0]
            .note
            .as_ref()
            .unwrap()
            .contains("2 public"));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(run(true).coverage.checked_count, 2);
        assert_eq!(calls.load(Ordering::SeqCst), 4);
        let failed = run(true);
        assert_eq!(failed.coverage.failed_count, 2);
        assert!(!failed.coverage.complete);
        assert!(failed
            .coverage
            .entries
            .iter()
            .any(|e| e.last_known_evidence.as_deref() == Some("GHSA-test-1234")));
        assert!(failed.payload.findings.is_empty());
        store
            .revoke_consent_policy(&key, OSV_API_DESTINATION)
            .unwrap();
        assert_eq!(run(false).coverage.checked_count, 0);
        assert_eq!(calls.load(Ordering::SeqCst), 5);
    }
}
