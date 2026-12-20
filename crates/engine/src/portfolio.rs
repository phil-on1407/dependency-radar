use chrono::{DateTime, Utc};
use philon_radar_core::{
    ConsentDuration, ProjectConsentPolicy, ScanMode, SourceClassification, SourceFreshness,
    OSV_API_DESTINATION,
};
use philon_radar_storage::{Storage, StorageError};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Serialize)]
pub struct Alert {
    pub id: String,
    pub package: String,
    pub versions: Vec<String>,
    pub paths: Vec<String>,
    pub aliases: Vec<String>,
}
#[derive(Serialize)]
pub struct Row {
    pub key: String,
    pub name: String,
    pub files: Vec<String>,
    pub github: bool,
    pub status: String,
    pub ended: String,
    pub partial: bool,
    pub stale: bool,
    pub missing: bool,
    pub checked: u64,
    pub unchecked: u64,
    pub alerts: Vec<Alert>,
    pub packages: BTreeSet<String>,
    pub mode: String,
    pub approved: bool,
    pub candidates: Vec<String>,
}

pub fn consent(store: &Storage, key: &str) -> Option<ProjectConsentPolicy> {
    let p = store.get_consent_policy(key, OSV_API_DESTINATION).ok()??;
    let age = Utc::now().timestamp()
        - DateTime::parse_from_rfc3339(&p.updated_at)
            .ok()?
            .timestamp();
    if p.scope_mode != "remembered"
        || p.revoked_at.is_some()
        || !(0..30 * 86400).contains(&age)
        || p.approved_keys.is_empty()
    {
        return None;
    }
    Some(ProjectConsentPolicy {
        project_key: p.project_key,
        destination: p.destination,
        duration: ConsentDuration::Remembered,
        approved_keys: p.approved_keys,
        revoked: false,
    })
}

pub fn rows(store: &Storage) -> Result<Vec<Row>, StorageError> {
    let mut rows = vec![];
    for project in store.list_projects()? {
        let key = project.project_key;
        let scans = store.list_scans(&key)?;
        let Some(last) = scans.first() else {
            rows.push(Row {
                github:key.starts_with("github_"),
                missing:!store.get_local_root(&key)?.is_some_and(|p|crate::github::available(&key,&p)),
                key,name:project.display_name,files:vec![],status:"ready".into(),ended:project.updated_at,
                partial:true,stale:false,checked:0,unchecked:0,alerts:vec![],packages:BTreeSet::new(),
                mode:"authorized_online".into(),approved:false,candidates:vec![],
            });
            continue;
        };
        let Some(latest) = store.get_scan(&last.scan_id)? else {
            continue;
        };
        let fallback = scans
            .iter()
            .skip(1)
            .find(|s| s.complete && s.status == "completed" && s.mode != "local_only");
        let mut history = vec![];
        if !last.complete || last.mode == "local_only" || last.status != "completed" {
            if let Some(old) = fallback {
                if let Some(scan) = store.get_scan(&old.scan_id)? {
                    history.push(scan);
                }
            }
        }
        let mut packages = BTreeSet::new();
        let mut alerts = vec![];
        let mut seen = BTreeSet::new();
        let mut stale = false;
        for scan in std::iter::once(&latest).chain(&history) {
            if scan.payload.scan.project_key != key {
                continue;
            }
            let now = Utc::now().timestamp();
            stale |= DateTime::parse_from_rfc3339(&scan.payload.scan.ended_at)
                .map_or(true, |v| now - v.timestamp() > 7 * 86400)
                || scan
                    .coverage
                    .sources
                    .iter()
                    .any(|s| s.freshness == SourceFreshness::Stale);
            for o in &scan.payload.occurrences {
                if !o.relative_locator.is_empty() {
                    packages.insert(o.canonical_name.clone());
                }
            }
            for f in &scan.payload.findings {
                let id = f
                    .aliases
                    .iter()
                    .chain([&f.advisory_id])
                    .find(|a| a.starts_with("CVE-"))
                    .unwrap_or(&f.advisory_id)
                    .clone();
                if !seen.insert((
                    id.clone(),
                    f.canonical_package.clone(),
                    f.affected_versions.clone(),
                )) {
                    continue;
                }
                let paths = f
                    .affected_paths
                    .iter()
                    .map(|p| {
                        let ws = p
                            .occurrence_ids
                            .first()
                            .and_then(|r| scan.payload.occurrences.iter().find(|o| o.id == *r))
                            .map_or(".", |o| o.workspace.as_str());
                        format!("{ws} · {}", p.steps.join(" → "))
                    })
                    .collect();
                let mut aliases = f.aliases.clone();
                aliases.push(f.advisory_id.clone());
                alerts.push(Alert {
                    id,
                    package: f.canonical_package.clone(),
                    versions: f.affected_versions.clone(),
                    paths,
                    aliases,
                });
            }
        }
        let c = &latest.coverage;
        let candidates = latest
            .payload
            .occurrences
            .iter()
            .filter(|o| {
                !o.relative_locator.is_empty()
                    && o.source_classification == SourceClassification::PublicRegistry
            })
            .filter_map(|o| {
                Some(format!(
                    "{}/{}@{}",
                    o.ecosystem,
                    o.canonical_name,
                    o.version.exact_value()?
                ))
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mode = store
            .get_project_preferences(&key)?
            .map_or(last.mode.clone(), |p| p.scan_mode);
        rows.push(Row {
            name: project.display_name,
            files:latest.payload.scan.lockfile_hashes.keys().cloned().collect(),
            github:key.starts_with("github_"),
            missing: !store
                .get_local_root(&key)?
                .is_some_and(|p| crate::github::available(&key,&p)),
            approved: consent(store, &key).is_some(),
            key,
            mode,
            status: last.status.clone(),
            ended: last.ended_at.clone(),
            partial: !last.complete || latest.payload.scan.mode == ScanMode::LocalOnly,
            stale,
            checked: c.checked_count,
            unchecked: c.unresolved_count
                + c.failed_count
                + c.not_requested_count
                + c.excluded_count
                + c.unsupported_count,
            packages,
            alerts,
            candidates,
        });
    }
    Ok(rows)
}

pub fn kev(raw: &str) -> Result<serde_json::Value, String> {
    let catalog = philon_radar_advisory::parse_kev_json(raw.as_bytes(), 16 * 1024 * 1024, false)
        .map_err(|_| "Invalid KEV JSON.")?;
    let date = DateTime::parse_from_rfc3339(&catalog.date_released)
        .map_err(|_| "Missing KEV timestamp.")?;
    if date > Utc::now() { return Err("KEV catalog is future dated.".into()); }
    Ok(
        serde_json::json!({"date":catalog.date_released,"ids":catalog.entries.keys().collect::<Vec<_>>(),"stale":Utc::now().timestamp()-date.timestamp()>7*86400}),
    )
}

pub fn epss(raw:&str)->Result<serde_json::Value,String> {
    let catalog=philon_radar_advisory::parse_epss_json(raw.as_bytes(), 16*1024*1024,false)
        .map_err(|_|"Invalid FIRST EPSS JSON.")?;
    forecast(catalog)
}

pub(crate) fn forecast(catalog:philon_radar_advisory::EpssCatalog)->Result<serde_json::Value,String>{
    let date=chrono::NaiveDate::parse_from_str(&catalog.score_date,"%Y-%m-%d")
        .map_err(|_|"Missing EPSS score date.")?;
    let age=(Utc::now().date_naive()-date).num_days();
    if age<0 || catalog.entries.values().any(|e|e.score_date!=catalog.score_date){
        return Err("Use a single EPSS score date through today.".into());
    }
    let scores=catalog.entries.iter().map(|(k,e)|(k,e.probability)).collect::<std::collections::BTreeMap<_,_>>();
    Ok(serde_json::json!({"date":catalog.score_date,"scores":scores,"stale":age>7}))
}
