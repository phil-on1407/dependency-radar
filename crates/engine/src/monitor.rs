use std::collections::BTreeSet;

use philon_radar_advisory::DEFAULT_CACHE_TTL_SECS;
use philon_radar_core::{Clock, ProjectConsentPolicy, ScanMode};
use serde::{Deserialize, Serialize};

pub const DAILY_REFRESH_INTERVAL_SECS: i64 = DEFAULT_CACHE_TTL_SECS;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorSettings {
    pub project_key: String,
    pub watch_lockfiles: bool,
    pub daily_advisory_refresh: bool,
    pub muted: bool,
    pub os_notifications_enabled: bool,
    pub last_refresh_epoch_secs: Option<i64>,
    pub last_source_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorNotification {
    pub fingerprint: String,
    pub channel: String, // "os" or "in_app_fallback"
    pub title: String,
    pub body: String,    // Privacy-preserving summary: generic counts only, no paths/private names.
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorCheckOutcome {
    pub should_query_advisories: bool,
    pub paused_reason: Option<String>,
    pub requires_identity_review: bool,
    pub next_planned_refresh_epoch_secs: Option<i64>,
    pub notification: Option<MonitorNotification>,
}

/// Clock-injected background monitor enforcing consent, revocation, zero-egress local-only mode,
/// zero background AI requests, unseen-identity review pauses, and deduplicated privacy-preserving alerts.
pub struct MonitorScheduler {
    seen_notifications: BTreeSet<String>,
}

impl Default for MonitorScheduler {
    fn default() -> Self {
        Self::new()
    }
}

pub struct RefreshContext<'a> {
    pub mode: ScanMode,
    pub online: bool,
    pub consent: Option<&'a ProjectConsentPolicy>,
    pub has_unseen_public_identities: bool,
    pub os_notifications_allowed: bool,
    pub latest_source_revision: Option<&'a str>,
    pub actionable_finding_delta: usize,
}

impl MonitorScheduler {
    pub fn new() -> Self {
        Self {
            seen_notifications: BTreeSet::new(),
        }
    }

    pub fn evaluate_tick(
        &mut self,
        settings: &mut MonitorSettings,
        context: RefreshContext<'_>,
        clock: &dyn Clock,
    ) -> MonitorCheckOutcome {
        let RefreshContext{mode,online,consent,has_unseen_public_identities,os_notifications_allowed,latest_source_revision,actionable_finding_delta}=context;
        let now = clock.now_epoch_secs();
        let next_planned = if settings.daily_advisory_refresh {
            Some(
                settings
                    .last_refresh_epoch_secs
                    .map(|last| (last + DAILY_REFRESH_INTERVAL_SECS).max(now))
                    .unwrap_or(now),
            )
        } else {
            None
        };

        // Never issue background outbound queries in local-only mode.
        if mode != ScanMode::AuthorizedOnline {
            return MonitorCheckOutcome {
                should_query_advisories: false,
                paused_reason: Some("Local-only mode active; zero outbound requests allowed.".to_string()),
                requires_identity_review: false,
                next_planned_refresh_epoch_secs: next_planned,
                notification: None,
            };
        }

        if let Some(pol) = consent {
            if pol.revoked || pol.project_key != settings.project_key {
                return MonitorCheckOutcome {
                    should_query_advisories: false,
                    paused_reason: Some("Outbound consent revoked; background refresh halted.".to_string()),
                    requires_identity_review: false,
                    next_planned_refresh_epoch_secs: next_planned,
                    notification: None,
                };
            }
        } else {
            return MonitorCheckOutcome {
                should_query_advisories: false,
                paused_reason: Some("No approved outbound consent policy.".to_string()),
                requires_identity_review: false,
                next_planned_refresh_epoch_secs: next_planned,
                notification: None,
            };
        }

        if !online {
            return MonitorCheckOutcome {
                should_query_advisories: false,
                paused_reason: Some("Offline; scheduled refresh paused until connectivity returns.".to_string()),
                requires_identity_review: false,
                next_planned_refresh_epoch_secs: next_planned,
                notification: None,
            };
        }

        if has_unseen_public_identities {
            return MonitorCheckOutcome {
                should_query_advisories: false,
                paused_reason: Some("New public package identities require consent review before querying.".to_string()),
                requires_identity_review: true,
                next_planned_refresh_epoch_secs: next_planned,
                notification: None,
            };
        }

        let due_by_clock = settings.daily_advisory_refresh
            && match settings.last_refresh_epoch_secs {
                None => true,
                Some(last) => now - last >= DAILY_REFRESH_INTERVAL_SECS,
            };

        let source_changed = match (settings.last_source_revision.as_deref(), latest_source_revision) {
            (Some(prev), Some(curr)) => prev != curr,
            (None, Some(_)) => true,
            _ => false,
        };

        let should_query = due_by_clock || source_changed;
        if should_query {
            settings.last_refresh_epoch_secs = Some(now);
            if let Some(rev) = latest_source_revision {
                settings.last_source_revision = Some(rev.to_string());
            }
        }

        // Deduplicated, privacy-preserving alert (counts only; never leaks paths or private names).
        let notification = if !settings.muted && actionable_finding_delta > 0 && should_query {
            let rev_tag = latest_source_revision.unwrap_or("unknown");
            let fp = format!("{}:{rev_tag}:{actionable_finding_delta}", settings.project_key);
            if self.seen_notifications.insert(fp.clone()) {
                let channel = if settings.os_notifications_enabled && os_notifications_allowed {
                    "os"
                } else {
                    "in_app_fallback"
                };
                Some(MonitorNotification {
                    fingerprint: fp,
                    channel: channel.to_string(),
                    title: "Dependency Radar".to_string(),
                    body: format!(
                        "{actionable_finding_delta} new advisory update(s) ready for local review."
                    ),
                })
            } else {
                None
            }
        } else {
            None
        };

        MonitorCheckOutcome {
            should_query_advisories: should_query,
            paused_reason: None,
            requires_identity_review: false,
            next_planned_refresh_epoch_secs: if settings.daily_advisory_refresh {
                Some(now + DAILY_REFRESH_INTERVAL_SECS)
            } else {
                None
            },
            notification,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all="camelCase")]
pub struct MonitorProbe {
    pub changed: bool,
    pub due: bool,
    pub paused: bool,
    pub next: i64,
    pub notice: Option<String>,
}

/// Compare confirmed package/advisory/version evidence, never counts alone.
pub fn new_matches(before:&philon_radar_core::ScanReport,after:&philon_radar_core::ScanReport)->usize {
    fn identities(report:&philon_radar_core::ScanReport)->BTreeSet<(&str,&str,&str,&str)> {
        report.findings.iter().filter(|f|f.evidence_state==philon_radar_core::EvidenceState::Affected)
            .flat_map(|f|f.affected_versions.iter().map(move |v|(f.ecosystem.as_str(),f.canonical_package.as_str(),f.advisory_id.as_str(),v.as_str()))).collect()
    }
    identities(after).difference(&identities(before)).count()
}

/// Only inspect previously identified inputs. A changed online project needs a manual review.
pub fn probe(store:&philon_radar_storage::Storage, settings:&MonitorSettings, scan_id:&str, now:i64)
    -> Result<MonitorProbe,String> {
    use philon_radar_local::{read_bounded_file,DiscoveryLimits};
    let key=&settings.project_key;
    let env=store.latest_good_scan(key).map_err(|_|"History unavailable.")?.ok_or("No saved scan.")?;
    let scan=&env.payload.scan;
    if env.scan_id!=scan_id || &scan.project_key!=key || scan.is_sample {
        return Err("Open the latest saved snapshot to resume monitoring.".into());
    }
    let last=chrono::DateTime::parse_from_rfc3339(&scan.ended_at).map_err(|_|"Invalid scan time.")?.timestamp();
    let next=last+DAILY_REFRESH_INTERVAL_SECS;
    let online=scan.mode==ScanMode::AuthorizedOnline && settings.daily_advisory_refresh;
    let due=online && now>=next;
    let mut changed=false;
    if settings.watch_lockfiles || due {
        let path=store.get_local_root(key).map_err(|_|"Project unavailable.")?.ok_or("Missing root.")?;
        let root=std::path::Path::new(&path);
        if crate::project_key_for_root(root).as_ref().ok()!=Some(key) {
            return Err("Reopen the selected folder.".into());
        }
        let mut budget=64*1024*1024;
        for (file,expected) in &scan.lockfile_hashes {
            let Ok(data)=read_bounded_file(root,file,DiscoveryLimits::default().max_file_bytes) else {
                changed=true;
                break;
            };
            if data.len()>budget {return Err("Monitoring paused at the 64 MiB read limit.".into());}
            budget-=data.len();
            if &crate::scan::hash_str(&data)!=expected { changed=true; break; }
        }
    }
    let approved=online && crate::portfolio::consent(store,key).is_some_and(|policy| {
        philon_radar_core::build_outbound_preview(&policy.destination,&env.payload.occurrences,None)
            .is_ok_and(|p| !p.candidate_public_keys.is_empty() && p.candidate_public_keys.iter().all(|k| policy.approved_keys.contains(k)))
    });
    Ok(MonitorProbe {changed, due:due && approved && !changed, paused:online && !approved, next,notice:None})
}

#[cfg(test)]
mod tests {
    use super::*;
    use philon_radar_core::{ConsentDuration, FixedClock, OSV_API_DESTINATION};

    fn active_consent() -> ProjectConsentPolicy {
        let mut approved = BTreeSet::new();
        approved.insert("npm/lodash@4.17.20".to_string());
        ProjectConsentPolicy {
            project_key: "proj_m".to_string(),
            destination: OSV_API_DESTINATION.to_string(),
            duration: ConsentDuration::Remembered,
            approved_keys: approved,
            revoked: false,
        }
    }

    #[test]
    fn enforces_local_only_zero_egress_revocation_sleep_wake_unseen_pause_and_notification_fallback() {
        let clock = FixedClock::new(1_000_000);
        let mut sched = MonitorScheduler::new();
        let mut settings = MonitorSettings {
            project_key: "proj_m".to_string(),
            watch_lockfiles: true,
            daily_advisory_refresh: true,
            muted: false,
            os_notifications_enabled: true,
            last_refresh_epoch_secs: Some(1_000_000),
            last_source_revision: Some("rev-1".to_string()),
        };
        let mut consent = active_consent();

        // Local-only mode emits zero outbound checks.
        let local = sched.evaluate_tick(&mut settings,RefreshContext {
            mode:ScanMode::LocalOnly, online:true, consent:Some(&consent), has_unseen_public_identities:false, os_notifications_allowed:true,
            latest_source_revision:Some("rev-2"), actionable_finding_delta:1
        },&clock);
        assert!(!local.should_query_advisories);
        assert!(local.notification.is_none());

        // Overnight sleep (advance 25 hours) triggers wake check with changed advisory source even with identical files.
        clock.advance_secs(25 * 3600);
        // OS notifications denied -> in_app_fallback with privacy-preserving summary.
        let wake = sched.evaluate_tick(&mut settings,RefreshContext {
            mode:ScanMode::AuthorizedOnline, online:true, consent:Some(&consent), has_unseen_public_identities:false, os_notifications_allowed:false,
            latest_source_revision:Some("rev-2"), actionable_finding_delta:2
        },&clock);
        assert!(wake.should_query_advisories);
        let notif = wake.notification.expect("expected deduplicated alert");
        assert_eq!(notif.channel, "in_app_fallback");
        assert!(notif.body.contains("2 new advisory update(s)"));
        assert!(!notif.body.contains("lodash"));

        // Duplicate notification with same revision & count is suppressed.
        let dup = sched.evaluate_tick(&mut settings,RefreshContext {
            mode:ScanMode::AuthorizedOnline, online:true, consent:Some(&consent), has_unseen_public_identities:false, os_notifications_allowed:false,
            latest_source_revision:Some("rev-2"), actionable_finding_delta:2
        },&clock);
        assert!(dup.notification.is_none());

        // Unseen public identity pauses refresh for review.
        let unseen = sched.evaluate_tick(&mut settings,RefreshContext {
            mode:ScanMode::AuthorizedOnline, online:true, consent:Some(&consent), has_unseen_public_identities:true, os_notifications_allowed:true,
            latest_source_revision:Some("rev-3"), actionable_finding_delta:1
        },&clock);
        assert!(!unseen.should_query_advisories);
        assert!(unseen.requires_identity_review);

        // Consent revocation halts background refresh immediately.
        consent.revoke();
        let revoked = sched.evaluate_tick(&mut settings,RefreshContext {
            mode:ScanMode::AuthorizedOnline, online:true, consent:Some(&consent), has_unseen_public_identities:false, os_notifications_allowed:true,
            latest_source_revision:Some("rev-4"), actionable_finding_delta:1
        },&clock);
        assert!(!revoked.should_query_advisories);
        assert!(revoked.paused_reason.unwrap().contains("revoked"));
    }
}
