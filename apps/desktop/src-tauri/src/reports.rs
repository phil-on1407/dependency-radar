use super::*;

fn prepare(
    state: &DesktopState,
    scan_id: &str,
    format: ReportFormat,
    paths: bool,
    decisions: bool,
    baseline: Option<String>,
) -> Result<(String, Option<PathBuf>), String> {
    let store = state.open_storage()?;
    let env = store
        .get_scan(scan_id)
        .map_err(|_| "Scan unavailable.")?
        .ok_or("Reopen the scan.")?;
    let scan = &env.payload.scan;
    if env.scan_id != scan_id || scan.is_sample || scan.canceled {
        return Err("Select a saved project scan.".into());
    }
    let root = if scan.project_key.starts_with("github_") {
        None
    } else {
        Some(PathBuf::from(
            store
                .get_local_root(&scan.project_key)
                .map_err(|_| "Project unavailable.")?
                .ok_or("Project root unavailable.")?,
        ))
    };
    let options = ReportExportOptions {
        format,
        scope_label: env.coverage.scope_description.clone(),
        include_relative_paths: paths,
        include_decisions: decisions,
        include_comparison: baseline.is_some(),
    };
    let reviews = if decisions {
        store
            .list_review_decisions(&scan.project_key)
            .map_err(|_| "Cannot read decisions.")?
    } else {
        vec![]
    };
    let comparison = if let Some(id) = baseline {
        let base = store
            .get_scan(&id)
            .map_err(|_| "Invalid baseline.")?
            .ok_or("Missing baseline.")?;
        if id == scan_id
            || base.payload.scan.project_key != scan.project_key
            || base.payload.scan.is_sample
            || base.payload.scan.canceled
        {
            return Err("Select another saved scan from this project.".into());
        }
        Some(philon_radar_core::compare_scans(
            &id,
            &base.payload,
            &base.coverage,
            scan_id,
            &env.payload,
            &env.coverage,
            "Baseline",
            "Current",
        ))
    } else {
        None
    };
    let report = build_portable_report(
        &env.payload,
        &env.coverage,
        &reviews,
        comparison.as_ref(),
        &options,
    );
    let text = match format {
        ReportFormat::Json => {
            serde_json::to_string_pretty(&report).map_err(|_| "Cannot encode report.")?
        }
        ReportFormat::Markdown => render_markdown_report(&report),
    };
    Ok((text, root))
}

#[tauri::command]
pub async fn compare_replacement(
    state: tauri::State<'_, DesktopState>,
    scan_id: String,
    relative: String,
) -> Result<Option<philon_radar_engine::replacement::Changes>, String> {
    let Some(selected) = rfd::AsyncFileDialog::new()
        .set_title("Select a replacement lockfile with the same name")
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let store = state.open_storage()?;
        let base = store
            .get_scan(&scan_id)
            .map_err(|_| "Invalid scan.")?
            .ok_or("Missing scan.")?;
        let key = &base.payload.scan.project_key;
        if key.starts_with("github_") {
            return Err("Select a local project.".into());
        }
        let root = store
            .get_local_root(key)
            .map_err(|_| "Missing folder.")?
            .ok_or("Missing folder.")?;
        philon_radar_engine::replacement::compare(
            &base.payload,
            Path::new(&root),
            &relative,
            selected.path(),
        )
        .map(Some)
    })
    .await
    .map_err(|_| "Replacement comparison interrupted.")?
}

#[tauri::command]
pub fn review_summaries(
    state: tauri::State<'_, DesktopState>,
    scan_id: String,
) -> Result<Vec<philon_radar_core::PortableExceptionSummary>, String> {
    let store = state.open_storage()?;
    let scan = store
        .get_scan(&scan_id)
        .map_err(|_| "Cannot read scan.")?
        .ok_or("Select a saved scan.")?;
    let decisions = store
        .list_review_decisions(&scan.payload.scan.project_key)
        .map_err(|_| "Cannot load decisions.")?;
    Ok(philon_radar_core::review_summaries(
        &scan.payload,
        &decisions,
    ))
}

#[tauri::command]
pub fn preview_report_export(
    state: tauri::State<'_, DesktopState>,
    scan_id: String,
    format: ReportFormat,
    paths: bool,
    decisions: bool,
    baseline: Option<String>,
) -> Result<String, String> {
    prepare(&state, &scan_id, format, paths, decisions, baseline).map(|(text, _)| text)
}

#[tauri::command]
pub async fn write_report_export(
    state: tauri::State<'_, DesktopState>,
    scan_id: String,
    format: ReportFormat,
    paths: bool,
    decisions: bool,
    baseline: Option<String>,
    preview: String,
) -> Result<bool, String> {
    let (text, root) = prepare(&state, &scan_id, format, paths, decisions, baseline)?;
    if text != preview {
        return Err("Evidence changed. Refresh the preview.".into());
    }
    let ext = if format == ReportFormat::Json {
        "json"
    } else {
        "md"
    };
    let Some(dest) = rfd::AsyncFileDialog::new()
        .set_title("Save outside the scanned project")
        .add_filter("Report", &[ext])
        .set_file_name(format!("dependency-report.{ext}"))
        .save_file()
        .await
    else {
        return Ok(false);
    };
    let dest = dest.path();
    if dest.extension().and_then(|s| s.to_str()) != Some(ext) {
        return Err(format!("Choose a .{ext} file."));
    }
    let overwrite = dest.exists();
    if overwrite
        && rfd::AsyncMessageDialog::new()
            .set_title("Replace existing report?")
            .set_description("The selected file will be replaced with the reviewed report.")
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            .await
            != rfd::MessageDialogResult::Yes
    {
        return Ok(false);
    }
    write_report_atomically(dest, root.as_deref(), &text, overwrite, None)
        .map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decisions_match_exact_scope_and_omit_reviewer_notes() {
        let mut env: ProtocolEnvelope<ScanReport> = serde_json::from_str(include_str!(
            "../../../../examples/protocol/full-scan.v1.json"
        ))
        .unwrap();
        env.payload.scan.is_sample = false;
        let dir = tempfile::tempdir().unwrap();
        let state = DesktopState::with_db_path(dir.path().join("db.sqlite3"));
        let mut db = state.open_storage().unwrap();
        let key = &env.payload.scan.project_key;
        db.upsert_project(key, "app", dir.path().to_str().unwrap())
            .unwrap();
        db.save_scan_snapshot(&env).unwrap();
        let f = &env.payload.findings[0];
        for workspace in [&env.payload.occurrences[0].workspace, "wrong-workspace"] {
            let d:ReviewDecision=serde_json::from_value(serde_json::json!({"decisionId":workspace,"scope":{"workspace":workspace,"ecosystem":f.ecosystem,
                "canonicalPackage":f.canonical_package,"projectKey":key,"packageVersion":f.affected_versions[0],"advisoryId":f.advisory_id},
                "owner":"private-owner","reason":"private-note","createdAt":"2019-01-01T00:00:00Z","expiresAt":"2020-01-01T00:00:00Z","status":"accepted_risk"})).unwrap();
            db.save_review_decision(&d).unwrap();
        }
        for format in [ReportFormat::Json, ReportFormat::Markdown] {
            let (text, _) = prepare(&state, &env.scan_id, format, false, true, None).unwrap();
            assert!(
                text.contains("AcceptedRisk")
                    && text.to_lowercase().contains("expired")
                    && text.contains("affected")
            );
            assert!(!text.contains("wrong-workspace") && !text.contains("private-"));
            assert!(!prepare(&state, &env.scan_id, format, false, false, None)
                .unwrap()
                .0
                .contains("AcceptedRisk"));
        }
    }

    #[test]
    fn saved_preview_and_file_match_with_paths_only_on_request() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir(&root).unwrap();
        let state = DesktopState::with_db_path(dir.path().join("db.sqlite3"));
        let mut env: ProtocolEnvelope<ScanReport> = serde_json::from_str(include_str!(
            "../../../../examples/protocol/full-scan.v1.json"
        ))
        .unwrap();
        env.payload.scan.is_sample = false;
        env.payload.occurrences[2].relative_locator = "packages/confirmed-lib".into();
        env.payload.findings[0].canonical_package =
            "evil|pkg <script> /Users/CANARY_PATH sk-SECRET123".into();
        let mut db = state.open_storage().unwrap();
        db.upsert_project(
            &env.payload.scan.project_key,
            "project",
            root.to_str().unwrap(),
        )
        .unwrap();
        db.save_scan_snapshot(&env).unwrap();
        let mut base = env.clone();
        base.scan_id = "previous".into();
        db.save_scan_snapshot(&base).unwrap();
        let text = prepare(
            &state,
            &env.scan_id,
            ReportFormat::Markdown,
            false,
            false,
            Some(base.scan_id),
        )
        .unwrap()
        .0;
        assert!(text.contains("## Changes"));
        assert!(prepare(
            &state,
            &env.scan_id,
            ReportFormat::Markdown,
            false,
            false,
            Some(env.scan_id.clone())
        )
        .is_err());
        let decisions = false;
        for format in [ReportFormat::Markdown, ReportFormat::Json] {
            for paths in [false, true] {
                let (text, boundary) =
                    prepare(&state, &env.scan_id, format, paths, decisions, None).unwrap();
                assert_eq!(boundary.as_ref(), Some(&root));
                assert_eq!(text.contains("packages/confirmed-lib"), paths);
                assert!(!text.contains("CANARY_PATH") && !text.contains("sk-SECRET123"));
                if format == ReportFormat::Markdown {
                    assert!(text.contains("&lt;script&gt;"));
                }
                let file = dir.path().join("outside");
                write_report_atomically(&file, boundary.as_deref(), &text, true, None).unwrap();
                assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
            }
        }
    }
}
