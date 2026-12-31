//! Candidate checks are session evidence. Never mutate the saved scan or extend project approval.
use super::*;
use philon_radar_core::{
    planner::{package_reviews, recheck_status, Compatibility, PackageReview},
    AdvisoryLookup, CandidateRecheckStatus, Clock, LookupResult, SystemClock,
};
use std::collections::{BTreeMap, BTreeSet};

const TTL: i64 = 900;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub plan: PackageReview,
    pub keys: Vec<String>,
    pub checks: BTreeMap<String, CandidateRecheckStatus>,
    pub recommended: BTreeSet<String>,
    pub checked_at: Option<i64>,
    expires_at: Option<i64>,
    #[serde(skip)]
    scan_id: String,
    #[serde(skip)]
    revision: Option<String>,
}

impl Review {
    fn pending(scan_id: &str, plan: PackageReview) -> Self {
        let keys = plan.target_keys().iter().map(|k| k.formatted()).collect();
        Self {
            plan,
            keys,
            checks: BTreeMap::new(),
            recommended: BTreeSet::new(),
            checked_at: None,
            expires_at: None,
            scan_id: scan_id.into(),
            revision: None,
        }
    }

    fn apply(&mut self, mut answers: BTreeMap<String, LookupResult>, now: i64) {
        self.checked_at = Some(now);
        self.expires_at = Some(now + TTL);
        self.checks.clear();
        self.recommended.clear();
        for key in self.plan.target_keys() {
            let result = recheck_status(answers.remove(&key.formatted()));
            self.checks.insert(key.exact_version, result);
        }
        for row in &self.plan.releases {
            if row.public
                && row.compatibility == Compatibility::Allowed
                && row.target.as_ref().and_then(|v| self.checks.get(v))
                    == Some(&CandidateRecheckStatus::CleanVerified)
            {
                self.recommended.insert(row.current.clone());
            }
        }
    }

    fn valid_for(&self, scan_id: &str, plan: &PackageReview, now: i64) -> bool {
        self.scan_id == scan_id
            && &self.plan == plan
            && self
                .checked_at
                .is_some_and(|t| (0..TTL).contains(&(now - t)))
    }
}

fn latest(store: &Storage, report: &ScanReport, scan_id: &str) -> bool {
    store
        .list_scans(&report.scan.project_key)
        .is_ok_and(|rows| {
            rows.iter()
                .any(|r| r.is_latest_good && r.scan_id == scan_id)
        })
}

pub fn review(
    state: &DesktopState,
    scan_id: &str,
    report: &ScanReport,
    finding_id: &str,
) -> Result<Review, String> {
    let f = report
        .findings
        .iter()
        .find(|f| f.id == finding_id)
        .ok_or("Finding unavailable.")?;
    let plan = package_reviews(report)
        .into_iter()
        .find(|p| p.package == f.canonical_package && p.ecosystem == f.ecosystem)
        .ok_or("No active package evidence.")?;
    if let Some(result) = checked_review(state, scan_id, report, &plan)? {
        return Ok(result);
    }
    Ok(Review::pending(scan_id, plan))
}

pub(super) fn checked_review(
    state: &DesktopState,
    scan_id: &str,
    report: &ScanReport,
    plan: &PackageReview,
) -> Result<Option<Review>, String> {
    let now = SystemClock.now_epoch_secs();
    let cached = state
        .upgrade_check
        .lock()
        .map_err(|_| "Check unavailable.")?
        .as_ref()
        .filter(|r| r.valid_for(scan_id, plan, now))
        .cloned();
    if let Some(result) = cached {
        let store = state.open_storage()?;
        let valid = match report.scan.mode {
            ScanMode::AuthorizedOnline => {
                philon_radar_engine::portfolio::consent(&store, &report.scan.project_key).is_some()
            }
            ScanMode::OfflineIndex => philon_radar_engine::index_action(
                &state.db_path.with_extension("osv.sqlite3"),
                "status",
                None,
                None,
            )
            .is_ok_and(|feeds| {
                feeds
                    .iter()
                    .find(|f| f.active && f.ecosystem == plan.ecosystem)
                    .is_some_and(|f| !f.stale && Some(&f.sha256) == result.revision.as_ref())
            }),
            _ => false,
        };
        if valid && latest(&store, report, scan_id) {
            return Ok(Some(result));
        }
    }
    Ok(None)
}

pub(super) fn evaluate(
    state: &DesktopState,
    scan_id: &str,
    finding_id: &str,
    approved: Option<Vec<String>>,
    cancel: &CancellationFlag,
) -> Result<Review, String> {
    let store = state.open_storage()?;
    let env = store
        .get_scan(scan_id)
        .map_err(|_| "Snapshot unavailable.")?
        .ok_or("Select a saved snapshot.")?;
    let report = &env.payload;
    if report.scan.is_sample || report.scan.canceled || env.scan_id != scan_id {
        return Err("Select a real scan.".into());
    }
    let mut result = review(state, scan_id, report, finding_id)?;
    let Some(approved) = approved else {
        return Ok(result);
    };
    let keys = result.plan.approved_targets(&approved)?;
    if !latest(&store, report, scan_id) {
        return Err("Rescan this project before checking targets.".into());
    }
    *state
        .upgrade_check
        .lock()
        .map_err(|_| "Check unavailable.")? = None;
    if cancel.is_canceled() {
        return Err("Check canceled.".into());
    }
    let answers = match report.scan.mode {
        ScanMode::AuthorizedOnline => {
            let policy = philon_radar_engine::portfolio::consent(&store, &report.scan.project_key)
                .ok_or("Approval expired or revoked. Rescan and review public versions.")?;
            let live = philon_radar_engine::live::Live::saved(&state.db_path, &policy, cancel, true);
            live.recheck_targets(&result.plan, &approved)?
        }
        ScanMode::OfflineIndex => {
            let index = philon_radar_engine::offline::Index::open_read_only(
                state.db_path.with_extension("osv.sqlite3"),
            )?
            .load_for(SystemClock.now_epoch_secs(), &keys, cancel)?;
            result.revision = index.sources.get(&result.plan.ecosystem).and_then(|s| s.revision.clone());
            index.query_keys(&keys)
        }
        _ => return Err("Scan with OSV or an offline index first.".into()),
    };
    if cancel.is_canceled() || !latest(&store, report, scan_id) {
        return Err("The check was canceled or superseded.".into());
    }
    result.apply(answers, SystemClock.now_epoch_secs());
    *state
        .upgrade_check
        .lock()
        .map_err(|_| "Check unavailable.")? = Some(result.clone());
    Ok(result)
}

#[tauri::command]
pub async fn review_upgrade(
    state: tauri::State<'_, DesktopState>,
    scan_id: String,
    finding_id: String,
    approved: Option<Vec<String>>,
    job_id: String,
) -> Result<Review, String> {
    if approved.is_none() {
        let state = state.inner().clone();
        return tauri::async_runtime::spawn_blocking(move || {
            evaluate(
                &state,
                &scan_id,
                &finding_id,
                None,
                &CancellationFlag::new(),
            )
        })
        .await
        .map_err(|_| "Plan loading interrupted.")?;
    }
    run_job(&state, job_id, move |state, cancel| {
        evaluate(state, &scan_id, &finding_id, approved, cancel)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approval_is_per_target_and_only_current_compatible_clean_checks_qualify() {
        let env: ProtocolEnvelope<ScanReport> = serde_json::from_str(include_str!(
            "../../../../examples/protocol/full-scan.v1.json"
        ))
        .unwrap();
        let mut result = Review::pending("a", package_reviews(&env.payload).remove(0));
        assert!(result.recommended.is_empty());
        let clean = || {
            [(
                String::from("npm/sample-lib@1.2.4"),
                LookupResult::Ok {
                    advisory_ids: vec![],
                },
            )]
            .into()
        };
        result.apply(clean(), 5);
        assert!(result.recommended.contains("1.2.3"));
        assert!(result.valid_for("a", &result.plan, 6));
        assert!(!result.valid_for("b", &result.plan, 6));
        assert!(!result.valid_for("a", &result.plan, 905));
        result.apply(
            [(
                result.keys[0].clone(),
                LookupResult::Ok {
                    advisory_ids: vec!["GHSA-0000-0000-0001".into()],
                },
            )]
            .into(),
            7,
        );
        assert!(result.recommended.is_empty());
        result.plan.releases[0].compatibility = Compatibility::Blocked;
        result.apply(clean(), 8);
        assert!(result.recommended.is_empty());
        result.plan.releases[0].compatibility = Compatibility::Unknown;
        result.apply(clean(), 9);
        assert!(result.recommended.is_empty());
        result.apply(BTreeMap::new(), 10);
        assert!(result.recommended.is_empty());
    }

    #[test]
    fn ai_sees_only_checked_package_evidence_without_paths_or_private_parent_names() {
        let mut env: ProtocolEnvelope<ScanReport> = serde_json::from_str(include_str!(
            "../../../../examples/protocol/full-scan.v1.json"
        ))
        .unwrap();
        env.payload.scan.is_sample = false;
        let mut sibling = env.payload.findings[0].clone();
        sibling.advisory_id = "GHSA-2222-3333-4444".into();
        sibling.aliases = vec!["CVE-2026-0002".into()];
        let mut advisory = env.payload.advisories[0].clone();
        advisory.id = sibling.advisory_id.clone();
        env.payload.advisories.push(advisory);
        env.payload.findings.push(sibling);
        let select = crate::assistant::Selection {
            profile_id: "deepseek".into(),
            action: AiActionKind::SuggestUpgrade,
            scan_id: env.scan_id.clone(),
            finding_id: env.payload.findings[0].id.clone(),
            version: "1.2.3".into(),
        };
        let input = select.evidence(&env.payload).unwrap();
        let mut result = Review::pending(&env.scan_id, package_reviews(&env.payload).remove(0));
        assert!(select.attach_review(&mut input.clone(), &result).is_err());
        let clean = || {
            [(
                String::from("npm/sample-lib@1.2.4"),
                LookupResult::Ok {
                    advisory_ids: vec![],
                },
            )]
            .into()
        };
        result.apply(clean(), 5);
        let mut checked = input.clone();
        select.attach_review(&mut checked, &result).unwrap();
        assert_eq!(checked.patch_candidates, ["1.2.4"]);
        assert!(checked.evidence_ids.contains(&"CVE-2026-0002".into()));
        let payload = serde_json::to_string(&checked).unwrap();
        assert!(!payload.contains("build-tool") && !payload.contains("package-lock.json"));
        result.plan.releases[0].compatibility = Compatibility::Blocked;
        result.apply(clean(), 6);
        let mut blocked = input;
        select.attach_review(&mut blocked, &result).unwrap();
        assert!(blocked.patch_candidates.is_empty());
        assert_ne!(blocked.fingerprint(), checked.fingerprint());
    }
}

#[test]
#[ignore = "Explicit OSV check with isolated public minimist versions only"]
fn public_target_round_trip() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("app");
    std::fs::create_dir(&root).unwrap();
    let state = DesktopState::with_db_path(tmp.path().join("test.db"));
    let key = philon_radar_engine::project_key_for_root(&root).unwrap();
    let mut db = state.open_storage().unwrap();
    db.upsert_project(&key, "release-check", root.to_str().unwrap())
        .unwrap();
    let cancel = CancellationFlag::new();
    let write = |version: &str| {
        let data = serde_json::json!({"name":"release-check","lockfileVersion":3,"packages":{
            "":{"name":"release-check","dependencies":{"minimist":"^1.2.5"}},
            "node_modules/minimist":{"version":version,"resolved":format!("https://registry.npmjs.org/minimist/-/minimist-{version}.tgz")}
        }});
        std::fs::write(root.join("package-lock.json"), data.to_string()).unwrap();
    };
    let scan = || {
        scan_folder(
            &state,
            root.to_str().unwrap(),
            "authorized_online",
            false,
            &cancel,
            None,
        )
        .unwrap()
    };
    write("1.2.5");
    let approved = ["npm/minimist@1.2.5".into()].into();
    db.save_consent_policy(&key, OSV_API_DESTINATION, "remembered", &approved)
        .unwrap();
    let before = scan();
    assert!(before.coverage.complete);
    let finding = before
        .payload
        .findings
        .iter()
        .find(|f| f.aliases.iter().any(|id| id == "CVE-2021-44906"))
        .unwrap();
    let selection = evaluate(&state, &before.scan_id, &finding.id, None, &cancel).unwrap();
    assert_eq!(selection.keys, ["npm/minimist@1.2.6"]);
    let checked = evaluate(
        &state,
        &before.scan_id,
        &finding.id,
        Some(selection.keys),
        &cancel,
    )
    .unwrap();
    assert!(checked.recommended.contains("1.2.5"));
    assert_eq!(
        db.get_consent_policy(&key, OSV_API_DESTINATION)
            .unwrap()
            .unwrap()
            .approved_keys,
        approved
    );
    write("1.2.6");
    let pending = scan();
    assert!(!pending.coverage.complete && pending.coverage.checked_count == 0);
    let compare = |db: &Storage, target: &str| {
        compare_persisted_snapshots(db, &before.scan_id, target, "before", "after")
            .unwrap()
            .overall_outcome
    };
    assert_eq!(
        compare(&db,&pending.scan_id),
        philon_radar_core::ComparisonOutcome::Unverified
    );
    let replacement = ["npm/minimist@1.2.6".into()].into();
    db.save_consent_policy(&key, OSV_API_DESTINATION, "remembered", &replacement)
        .unwrap();
    let after = scan();
    assert!(after.coverage.complete && after.coverage.checked_count == 1);
    assert_eq!(
        compare(&db,&after.scan_id),
        philon_radar_core::ComparisonOutcome::ResolvedInLockfile
    );
}
