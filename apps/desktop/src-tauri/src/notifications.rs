//! The renderer can opt in but cannot supply native notification text.
use super::*;

#[tauri::command]
pub async fn request_notifications() -> bool {
    #[cfg(target_os = "macos")]
    {
        notify_rust::check_bundle().is_ok() && notify_rust::request_auth().await.unwrap_or(false)
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

fn native(body: &str) -> bool {
    #[cfg(target_os = "macos")]
    if notify_rust::check_bundle().is_err()
        || !notify_rust::get_notification_settings_blocking().is_ok_and(|s| {
            matches!(
                s.authorization_status,
                mac_usernotifications::AuthorizationStatus::Authorized
                    | mac_usernotifications::AuthorizationStatus::Provisional
            )
        })
    {
        return false;
    }
    let mut alert = notify_rust::Notification::new();
    let brand = app_info().brand;
    #[cfg(windows)]
    alert.app_id(&brand.app_identifier);
    alert
        .appname(&brand.display_name)
        .summary(&brand.display_name)
        .body(body)
        .show()
        .is_ok()
}

#[derive(Serialize, Deserialize)]
struct Notice {
    scan: String,
    body: String,
}

fn deliver(
    store: &mut Storage,
    settings: &MonitorSettings,
    id: &str,
    files: bool,
    body: String,
    send: impl FnOnce(&str) -> bool,
) -> Option<String> {
    if settings.muted || (!settings.watch_lockfiles && !settings.daily_advisory_refresh) {
        return None;
    }
    let event = Notice {
        scan: id.into(),
        body,
    };
    let value = serde_json::to_string(&event).ok()?;
    if !store
        .claim_monitor_notice(&settings.project_key, id, files, &value)
        .ok()?
    {
        return None;
    }
    if settings.os_notifications_enabled {
        // Keep a local copy even when the OS accepts but suppresses a banner.
        send(&event.body);
    }
    Some(event.body)
}

pub(super) fn completed(mut store: Storage, env: &ProtocolEnvelope<ScanReport>, previous: &str) {
    let key = &env.payload.scan.project_key;
    let Ok(settings) = commands::read_monitor(&store, key.clone()) else {
        return;
    };
    let Ok(Some(base)) = store.get_scan(previous) else {
        return;
    };
    if &base.payload.scan.project_key != key
        || base.payload.scan.mode != env.payload.scan.mode
        || base.scan_id == env.scan_id
    {
        return;
    }
    let count = philon_radar_engine::monitor::new_matches(&base.payload, &env.payload);
    let mut message = if count > 0 {
        format!(
            "{count} new advisory {}. Review Findings.",
            if count == 1 { "match" } else { "matches" }
        )
    } else if !env.coverage.complete {
        "Scheduled check incomplete. Review coverage.".into()
    } else if base.payload.scan.lockfile_hashes != env.payload.scan.lockfile_hashes {
        "Dependency files changed. Review the updated scan.".into()
    } else {
        return;
    };
    if count > 0 && !env.coverage.complete {
        message.push_str(" Coverage is partial.");
    }
    deliver(&mut store, &settings, &env.scan_id, false, message, native);
}

pub(super) fn probe_notice(
    mut store: Storage,
    key: &str,
    id: &str,
    changed: bool,
    stable: bool,
) -> Option<String> {
    let settings = commands::read_monitor(&store, key.to_string()).ok()?;
    if settings.muted {
        return None;
    }
    if changed && stable && settings.watch_lockfiles {
        let scan = store.latest_good_scan(key).ok()??;
        if scan.scan_id == id && scan.payload.scan.mode == ScanMode::AuthorizedOnline {
            deliver(
                &mut store,
                &settings,
                id,
                true,
                "Dependency files changed. Rescan to review public lookups.".into(),
                native,
            );
        }
    }
    let raw = store.get_setting(&format!("monitor-scan:{key}")).ok()??;
    let event: Notice = serde_json::from_str(&raw).ok()?;
    (event.scan == id).then_some(event.body)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mute_opt_in_fallback_and_once_per_project_survive_restart() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("test.sqlite3");
        let mut store = Storage::open(&file).unwrap();
        let mut env: ProtocolEnvelope<ScanReport> = serde_json::from_str(include_str!(
            "../../../../examples/protocol/full-scan.v1.json"
        ))
        .unwrap();
        env.payload.scan.is_sample = false;
        let key = env.payload.scan.project_key.clone();
        store.upsert_project(&key, "private", "private").unwrap();
        store.save_scan_snapshot(&env).unwrap();
        let id = &env.scan_id;
        let mut settings = MonitorSettings {
            project_key: key.clone(),
            watch_lockfiles: true,
            ..Default::default()
        };
        assert!(!settings.os_notifications_enabled);
        let mut calls = 0;
        let mut send = |_: &str| {
            calls += 1;
            false
        };
        settings.muted = true;
        assert!(deliver(&mut store, &settings, id, true, "Muted".into(), &mut send).is_none());
        settings.muted = false;
        assert!(deliver(
            &mut store,
            &settings,
            id,
            true,
            "Only in app".into(),
            &mut send
        )
        .is_some());
        settings.os_notifications_enabled = true;
        store
            .set_setting(
                &format!("monitor:{key}"),
                &serde_json::to_string(&settings).unwrap(),
            )
            .unwrap();
        assert!(deliver(
            &mut store,
            &settings,
            "stale",
            false,
            "Old".into(),
            &mut send
        )
        .is_none());
        assert_eq!(
            deliver(
                &mut store,
                &settings,
                id,
                false,
                "Review Findings.".into(),
                &mut send
            )
            .as_deref(),
            Some("Review Findings.")
        );
        drop(store);
        let mut reopened = Storage::open(&file).unwrap();
        assert!(deliver(
            &mut reopened,
            &settings,
            id,
            false,
            "Again".into(),
            &mut send
        )
        .is_none());
        assert_eq!(calls, 1);
        assert_eq!(
            probe_notice(reopened, &key, id, false, false).as_deref(),
            Some("Review Findings.")
        );
        let mut db = Storage::open(&file).unwrap();
        db.delete_project(&key).unwrap();
        assert!(db
            .get_setting(&format!("monitor-scan:{key}"))
            .unwrap()
            .is_none());
        assert!(db.get_setting(&format!("monitor:{key}")).unwrap().is_none());
    }

    #[test]
    fn scheduled_changes_use_new_identities_and_do_not_disclose_private_fields() {
        let mut base: ProtocolEnvelope<ScanReport> = serde_json::from_str(include_str!(
            "../../../../examples/protocol/full-scan.v1.json"
        ))
        .unwrap();
        base.payload.scan.is_sample = false;
        let key = base.payload.scan.project_key.clone();
        let mut next = base.clone();
        next.scan_id = "second".into();
        next.payload.findings[0].advisory_id = "GHSA-other".into();
        assert_eq!(
            philon_radar_engine::monitor::new_matches(&base.payload, &next.payload),
            1
        );
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("test.sqlite3");
        let mut db = Storage::open(&file).unwrap();
        db.upsert_project(&key, "private", "private").unwrap();
        let settings = MonitorSettings {
            project_key: key.clone(),
            daily_advisory_refresh: true,
            ..Default::default()
        };
        db.set_setting(
            &format!("monitor:{key}"),
            &serde_json::to_string(&settings).unwrap(),
        )
        .unwrap();
        db.save_scan_snapshot(&base).unwrap();
        db.save_scan_snapshot(&next).unwrap();
        completed(db, &next, &base.scan_id);
        let body = probe_notice(
            Storage::open(&file).unwrap(),
            &key,
            &next.scan_id,
            false,
            false,
        )
        .unwrap();
        assert!(
            body.starts_with("1 new")
                && !body.contains("GHSA")
                && !body.contains("sample-lib")
                && !body.contains("private")
        );
        next.payload.findings[0].evidence_state = philon_radar_core::EvidenceState::Unverified;
        assert_eq!(
            philon_radar_engine::monitor::new_matches(&base.payload, &next.payload),
            0
        );
    }
}
