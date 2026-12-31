use super::*;
use philon_radar_engine::scan::PreparedProject;

pub struct Pending {
    id: String,
    root: String,
    project: PreparedProject,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    id: String,
    key: String,
    name: String,
    github: bool,
    files: Vec<String>,
    dependencies: usize,
    keys: Vec<String>,
    excluded: usize,
    issues: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Folder(String),
    Github(String),
    Saved(String),
}

fn prepare(
    state: &DesktopState,
    source: Source,
    id: String,
    cancel: &CancellationFlag,
    progress: impl Fn(&str, usize, Option<usize>),
) -> Result<Preview, String> {
    let mut store = state.open_storage()?;
    let (root, remote, expected) = match source {
        Source::Folder(path) => (path, false, None),
        Source::Github(url) => (url, true, None),
        Source::Saved(key) => {
            let path = store
                .get_local_root(&key)
                .map_err(|_| "Project unavailable.")?
                .ok_or("No saved location.")?;
            (path, key.starts_with("github_"), Some(key))
        }
    };
    let repo = if remote {
        Some(github::Repository::parse(&root)?)
    } else {
        None
    };
    let root = match &repo {
        Some(r) => r.url(),
        None => std::fs::canonicalize(root)
            .map_err(|_| "Select a readable project folder.")?
            .into_os_string()
            .into_string()
            .map_err(|_| "Invalid project path.")?,
    };
    if expected.as_ref().is_some_and(|key| {
        !github::available(key, &root)
            || (!remote
                && philon_radar_engine::project_key_for_root(Path::new(&root))
                    .ok()
                    .as_ref()
                    != Some(key))
    }) {
        return Err("Project location changed. Add it again.".into());
    }
    let project = PreparedProject::read(
        Path::new(&root),
        repo.as_ref(),
        cancel,
        |_, n, total, msg| progress(msg, n, total),
    )
    .map_err(|e| e.to_string())?;
    if cancel.is_canceled() {
        return Err("Preparation canceled.".into());
    }
    if project.lockfile_hashes.is_empty() {
        return Err(
            "No supported dependency files. Choose the project root with its lockfile.".into(),
        );
    }
    let outbound = project.outbound().map_err(|e| e.to_string())?;
    let preview = Preview {
        id: id.clone(),
        key: project.key.clone(),
        name: project.preview.root_display_name.clone(),
        github: remote,
        files: project.lockfile_hashes.keys().cloned().collect(),
        dependencies: project
            .inventory
            .occurrences
            .iter()
            .filter(|o| !o.relative_locator.is_empty())
            .count(),
        keys: outbound.candidate_public_keys,
        excluded: outbound.excluded_entries.len(),
        issues: project
            .inventory
            .issues
            .iter()
            .chain(&project.preview.issues)
            .take(8)
            .map(|i| i.message.clone())
            .collect(),
    };
    if cancel.is_canceled() {
        return Err("Preparation canceled.".into());
    }
    store
        .upsert_project(&preview.key, &preview.name, &root)
        .map_err(|_| "Cannot add project.")?;
    *state
        .pending
        .lock()
        .map_err(|_| "Cannot hold project preview.")? = Some(Pending { id, root, project });
    Ok(preview)
}

#[tauri::command]
pub async fn prepare_project(
    state: tauri::State<'_, DesktopState>,
    source: Source,
    job_id: String,
    on_progress: tauri::ipc::Channel<serde_json::Value>,
) -> Result<Preview, String> {
    run_job(&state, job_id.clone(), move |state, cancel| {
        prepare(
            state,
            source,
            job_id,
            cancel,
            |message, completed, total| {
                let _ = on_progress.send(
                    serde_json::json!({ "message":message,"completed":completed,"total":total }),
                );
            },
        )
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    id: String,
    mode: String,
    approved_keys: Vec<String>,
    check_installed: bool,
}

fn start(
    state: &DesktopState,
    selection: Selection,
    cancel: &CancellationFlag,
    send: impl FnMut(ProgressEvent),
) -> Result<ProtocolEnvelope<ScanReport>, String> {
    let mut store = state.open_storage()?;
    let mode = parse_scan_mode(&selection.mode)?;
    let index = state.db_path.with_extension("osv.sqlite3");
    let offline = mode == ScanMode::OfflineIndex;
    if offline {
        philon_radar_engine::index_action(&index, "status", None, None)?
            .first()
            .ok_or("Import a reviewed OSV index in Settings before scanning.")?;
    }
    let mut slot = state
        .pending
        .lock()
        .map_err(|_| "Project preview unavailable.")?;
    let pending = slot
        .as_ref()
        .filter(|p| p.id == selection.id)
        .ok_or("Preview expired. Select the project again.")?;
    let key = pending.project.key.clone();
    let reviewed = pending
        .project
        .outbound()
        .map_err(|e| e.to_string())?
        .candidate_public_keys;
    if reviewed.is_empty() {
        return Err(
            "No eligible exact public versions. Check your lockfile and registry sources.".into(),
        );
    }
    if store
        .get_local_root(&key)
        .map_err(|_| "Project unavailable.")?
        .as_ref()
        != Some(&pending.root)
    {
        return Err("Project moved or removed. Reopen the project.".into());
    }
    if cancel.is_canceled() {
        return Err("Scan canceled.".into());
    }
    let consent = match mode {
        ScanMode::AuthorizedOnline if selection.approved_keys == reviewed => {
            store
                .save_consent_policy(
                    &key,
                    OSV_API_DESTINATION,
                    "remembered",
                    &reviewed.into_iter().collect(),
                )
                .map_err(|_| "Could not save approval.")?;
            Some(
                philon_radar_engine::portfolio::consent(&store, &key)
                    .ok_or("Approval unavailable.")?,
            )
        }
        ScanMode::OfflineIndex if selection.approved_keys.is_empty() => None,
        _ => return Err("Review the public versions for the selected mode.".into()),
    };
    let Pending { root, project, .. } = slot.take().ok_or("Missing preview.")?;
    drop(slot);
    let live = consent
        .as_ref()
        .map(|policy| philon_radar_engine::live::Live::saved(&state.db_path, policy, cancel, false));
    let env = project
        .scan(
            RepositoryScanOptions {
                root: Path::new(&root),
                mode,
                check_installed: selection.check_installed,
                destination: OSV_API_DESTINATION,
                consent_policy: consent.as_ref(),
                lookup: live
                    .as_ref()
                    .map(|v| v as &dyn philon_radar_core::AdvisoryLookup),
                storage: Some(&mut store),
                cancel,
            },
            offline.then_some(index.as_path()),
            send,
        )
        .map_err(|e| e.to_string())?;
    if !env.payload.scan.canceled {
        let filters = store
            .get_project_preferences(&key)
            .map_err(|e| e.to_string())?
            .map_or_else(|| "{}".into(), |p| p.filters_json);
        store
            .save_project_preferences(&key, mode_to_key(mode), &filters)
            .map_err(|e| e.to_string())?;
    }
    Ok(env)
}

#[tauri::command]
pub async fn scan_prepared(
    state: tauri::State<'_, DesktopState>,
    selection: Selection,
    job_id: String,
    on_progress: tauri::ipc::Channel<ProgressEvent>,
) -> Result<ProtocolEnvelope<ScanReport>, String> {
    run_job(&state, job_id, move |state, cancel| {
        start(state, selection, cancel, |event| {
            let _ = on_progress.send(event);
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn add_does_not_scan_or_approve_and_changed_selection_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let state = DesktopState::with_db_path(dir.path().join("db.sqlite3"));
        std::fs::write(
            dir.path().join("package-lock.json"),
            include_str!("../../../../fixtures/npm/v2-no-double-count/package-lock.json"),
        )
        .unwrap();
        let cancel = CancellationFlag::new();
        let preview = prepare(
            &state,
            Source::Folder(dir.path().to_str().unwrap().into()),
            "first".into(),
            &cancel,
            |_, _, _| {},
        )
        .unwrap();
        assert_eq!(preview.keys, ["npm/mini-util@1.2.3"]);
        let store = state.open_storage().unwrap();
        assert!(store.latest_good_scan(&preview.key).unwrap().is_none());
        assert_eq!(
            philon_radar_engine::portfolio::rows(&store).unwrap()[0].status,
            "ready"
        );
        let selection = Selection {
            id: preview.id,
            mode: "authorized_online".into(),
            approved_keys: vec!["npm/wrong@1".into()],
            check_installed: false,
        };
        assert!(start(&state, selection, &cancel, |_| {}).is_err());
        assert!(philon_radar_engine::portfolio::consent(&store, &preview.key).is_none());
    }

    #[test]
    fn scan_matches_a_dated_index_and_returns_cve_score_and_branch_fix_without_online_consent() {
        let dir = tempfile::tempdir().unwrap();
        let state = DesktopState::with_db_path(dir.path().join("db.sqlite3"));
        let root = dir.path().join("app");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(
            root.join("package-lock.json"),
            include_str!("../../../../fixtures/npm/v2-no-double-count/package-lock.json"),
        )
        .unwrap();
        let cancel = CancellationFlag::new();
        let preview = prepare(
            &state,
            Source::Folder(root.to_str().unwrap().into()),
            "offline".into(),
            &cancel,
            |_, _, _| {},
        )
        .unwrap();
        let index = state.db_path.with_extension("osv.sqlite3");
        let feed = dir.path().join("test-feed.json");
        let now = chrono::Utc::now().to_rfc3339();
        let doc = serde_json::json!({"source":"OSV","ecosystem":"npm","generated":now,"license":"test-only","complete":true,"records":[{
            "id":"GHSA-0000-0000-0001","aliases":["CVE-2025-0001"],"modified":now,
            "severity":[{"type":"CVSS_V3","score":"CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H"}],
            "affected":[{"package":{"ecosystem":"npm","name":"mini-util"},"ranges":[{"type":"SEMVER","events":[{"introduced":"0"},{"fixed":"1.2.4"}]}]}]
        }]});
        std::fs::write(&feed, doc.to_string()).unwrap();
        let review =
            philon_radar_engine::index_action(&index, "preview", Some(&feed), None).unwrap();
        philon_radar_engine::index_action(&index, "import", Some(&feed), Some(&review[0].sha256))
            .unwrap();
        let result = start(
            &state,
            Selection {
                id: preview.id,
                mode: "offline_index".into(),
                approved_keys: vec![],
                check_installed: false,
            },
            &cancel,
            |_| {},
        )
        .unwrap();
        assert_eq!(result.coverage.checked_count, 1);
        let f = &result.payload.findings[0];
        assert_eq!(f.aliases, ["CVE-2025-0001"]);
        assert!(matches!(
            f.severity,
            philon_radar_core::SeverityValue::Known {
                score: Some(7.5),
                ..
            }
        ));
        assert_eq!(f.patch_candidates[0].target_version, "1.2.4");
        let view = |approved| upgrades::evaluate(&state, &result.scan_id, &f.id, approved, &cancel);
        let preview_only = view(None).unwrap();
        assert!(preview_only.recommended.is_empty());
        assert!(view(Some(vec!["npm/mini-util@9.9.9".into()])).is_err());
        let checked = view(Some(preview_only.keys)).unwrap();
        assert_eq!(checked.checks["1.2.4"],philon_radar_core::CandidateRecheckStatus::CleanVerified);
        // The fixture pins 1.2.3. Even a clean target must not override that constraint.
        assert_eq!(checked.plan.releases[0].compatibility,philon_radar_core::planner::Compatibility::Blocked);
        assert!(checked.recommended.is_empty());
        assert!(view(None).unwrap().checked_at.is_some());
        let other = doc.to_string().replace("\"npm\"", "\"RubyGems\"")
            .replace("GHSA-0000-0000-0001", "GHSA-0000-0000-0002");
        std::fs::write(&feed, other).unwrap();
        let ruby = philon_radar_engine::index_action(&index, "preview", Some(&feed), None).unwrap();
        philon_radar_engine::index_action(&index, "import", Some(&feed), Some(&ruby[0].sha256)).unwrap();
        assert!(view(None).unwrap().checked_at.is_some());
        assert_eq!(view(Some(checked.keys.clone())).unwrap().checks["1.2.4"],
            philon_radar_core::CandidateRecheckStatus::CleanVerified);
        std::fs::write(&feed, doc.to_string().replace("1.2.4", "1.2.5")).unwrap();
        let newer = philon_radar_engine::index_action(&index, "preview", Some(&feed), None).unwrap();
        philon_radar_engine::index_action(&index, "import", Some(&feed), Some(&newer[0].sha256)).unwrap();
        assert!(view(None).unwrap().checked_at.is_none());
        assert!(matches!(view(Some(checked.keys)).unwrap().checks["1.2.4"],
            philon_radar_core::CandidateRecheckStatus::HasOtherAdvisories { .. }));
        philon_radar_engine::index_action(&index,"clear",None,None).unwrap();
        assert!(view(None).unwrap().checked_at.is_none());
        assert!(philon_radar_engine::portfolio::consent(
            &state.open_storage().unwrap(),
            &preview.key
        )
        .is_none());
    }
}
