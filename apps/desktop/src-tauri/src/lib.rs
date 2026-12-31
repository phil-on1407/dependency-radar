mod reports;
mod network;
mod notifications;
mod patch_prompt;
mod advisory_link;
mod upgrades;
mod setup;
mod assistant;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, Mutex};

use philon_radar_ai::{
    execute_grounded_action, preview_action, AiActionKind, AiEvidenceInput, AiProfileSummary,
    AiRequestPreview, CancellationHandle, ConnectionTestResult, GroundedAiResponse,
    ProviderProfile, ProviderRegistry, SecretStore, SessionSecretStore, UreqAiTransport,
};
use philon_radar_core::{
    app_info, build_outbound_preview, build_portable_report,
    build_upgrade_plan as core_build_upgrade_plan, render_markdown_report, validate_external_url,
    write_report_atomically, AppInfo, ComparisonReport, DecisionAuditEntry, DemoCaseId,
    OutboundPreview, ProgressEvent, ProtocolEnvelope, ReportExportOptions, ReportFormat, ReviewDecision, ScanMode,
    ScanReport, UpgradePlan, OSV_API_DESTINATION,
};
use philon_radar_engine::github;
use philon_radar_engine::{
    compare_persisted_snapshots, run_demo_compare, run_demo_scan, run_repository_scan,
    MonitorSettings, RepositoryScanOptions,
};
use philon_radar_local::{discover_repository, CancellationFlag, DiscoveryLimits, DiscoveryPreview};
use philon_radar_storage::{Storage, StoredProjectPreferences, StoredScanSummary};
use serde::{Deserialize, Serialize};

fn resolve_fixtures_dir() -> Result<PathBuf, String> {
    Ok(PathBuf::new())
}

fn default_db_path() -> PathBuf {
    if let Ok(explicit) = std::env::var("PHILON_RADAR_DB_PATH") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    #[cfg(target_os = "macos")]
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("philon-radar")
            .join("radar.sqlite3");
    }
    #[cfg(target_os = "windows")]
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata)
            .join("philon-radar")
            .join("radar.sqlite3");
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            return PathBuf::from(xdg).join("philon-radar").join("radar.sqlite3");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("philon-radar")
                .join("radar.sqlite3");
        }
    }
    std::env::temp_dir()
        .join("philon-radar")
        .join("radar.sqlite3")
}

#[derive(Clone)]
pub struct DesktopState {
    pub db_path: PathBuf,
    pub active_jobs: Arc<Mutex<HashMap<String, CancellationFlag>>>,
    upgrade_check:Arc<Mutex<Option<upgrades::Review>>>,
    pending:Arc<Mutex<Option<setup::Pending>>>,
    ai_jobs: Arc<Mutex<HashMap<String,CancellationHandle>>>,
    pub ai_registry: Arc<Mutex<ProviderRegistry>>,
    pub ai_secrets: Arc<SessionSecretStore>,
}

impl Default for DesktopState {
    fn default() -> Self {
        Self {
            db_path: default_db_path(),
            active_jobs: Arc::new(Mutex::new(HashMap::new())),
            pending:Default::default(),
            upgrade_check:Default::default(),
            ai_jobs: Default::default(),
            ai_registry: Arc::new(Mutex::new(ProviderRegistry::new())),
            ai_secrets: Arc::new(SessionSecretStore::new()),
        }
    }
}

impl DesktopState {
    pub fn with_db_path(db_path: PathBuf) -> Self {
        Self {
            db_path,
            active_jobs: Arc::new(Mutex::new(HashMap::new())),
            pending:Default::default(),
            upgrade_check:Default::default(),
            ai_jobs: Default::default(),
            ai_registry: Arc::new(Mutex::new(ProviderRegistry::new())),
            ai_secrets: Arc::new(SessionSecretStore::new()),
        }
    }

    fn open_storage(&self) -> Result<Storage, String> {
        Storage::open(&self.db_path).map_err(|e| e.to_string())
    }

    fn register_job(&self, job_id: &str) -> Result<CancellationFlag,String> {
        let flag = CancellationFlag::new();
        let mut jobs = self.active_jobs.lock().map_err(|_| "Job registry unavailable.")?;
        if !jobs.is_empty() {
            return Err("A repository scan is already running. Wait for it to finish or cancel it.".into());
        }
        jobs.insert(job_id.to_owned(),flag.clone());
        Ok(flag)
    }

    fn finish_job(&self, job_id: &str) {
        if let Ok(mut map) = self.active_jobs.lock() {
            map.remove(job_id);
        }
    }

    pub fn cancel_job(&self, job_id: &str) -> bool {
        if let Ok(map) = self.active_jobs.lock() {
            if let Some(flag) = map.get(job_id) {
                flag.cancel();
                return true;
            }
        }
        false
    }
}

/// Summary row shown in the Recent Projects list. Excludes raw host paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectListItem {
    pub project_key: String,
    pub display_name: String,
    pub root_exists: bool,
    pub scan_mode: String,
    pub last_scan: Option<StoredScanSummary>,
    pub updated_at: String,
}

/// Local-only snapshot wrapper returning both portable evidence and root validity.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedProjectSnapshot {
    pub project_key: String,
    pub display_name: String,
    pub root_exists: bool,
    pub scan_mode: String,
    pub filters_json: String,
    pub snapshot: Option<ProtocolEnvelope<ScanReport>>,
}

// Inventory snapshots stay readable. A new desktop scan always uses an advisory source.
fn rescan_mode(saved:Option<&str>)->Result<&'static str,String>{
    match saved {
        Some("offline_index")=>Ok("offline_index"),
        None | Some("local_only" | "local-only" | "authorized_online" | "online")=>Ok("authorized_online"),
        _=>Err("Unknown advisory source. Reopen the project.".into()),
    }
}

fn parse_scan_mode(mode: &str) -> Result<ScanMode, String> {
    match mode {
        "local_only" | "local-only" => Ok(ScanMode::LocalOnly),
        "offline_index" => Ok(ScanMode::OfflineIndex),
        "authorized_online" | "online" => Ok(ScanMode::AuthorizedOnline),
        other => Err(format!("Invalid scan mode '{other}'.")),
    }
}

fn mode_to_key(mode: ScanMode) -> &'static str {
    match mode {
        ScanMode::LocalOnly => "local_only",
        ScanMode::AuthorizedOnline => "authorized_online",
        ScanMode::OfflineIndex => "offline_index",
        ScanMode::DemoFixture => "demo_fixture",
        ScanMode::Unknown => "local_only",
    }
}

pub fn list_projects_with_state(state: &DesktopState) -> Result<Vec<ProjectListItem>, String> {
    let store = state.open_storage()?;
    let projects = store.list_projects().map_err(|e| e.to_string())?;
    let mut items = Vec::with_capacity(projects.len());
    for proj in projects {
        let root_exists = store
            .get_local_root(&proj.project_key)
            .map_err(|e| e.to_string())?
            .map(|p| github::available(&proj.project_key,&p))
            .unwrap_or(false);
        let prefs = store
            .get_project_preferences(&proj.project_key)
            .map_err(|e| e.to_string())?;
        let scans = store
            .list_scans(&proj.project_key)
            .map_err(|e| e.to_string())?;
        let last_scan = scans
            .iter()
            .find(|s| s.is_latest_good)
            .cloned()
            .or_else(|| scans.into_iter().next());
        items.push(ProjectListItem {
            project_key: proj.project_key,
            display_name: proj.display_name,
            root_exists,
            scan_mode: prefs
                .map(|p| p.scan_mode)
                .unwrap_or_else(|| "local_only".to_string()),
            last_scan,
            updated_at: proj.updated_at,
        });
    }
    Ok(items)
}

pub fn open_project_with_state(
    state: &DesktopState,
    root_path: &str,
    mode: &str,
    check_installed: bool,
    job_id: Option<&str>,
) -> Result<ProtocolEnvelope<ScanReport>, String> {
    let job = job_id.unwrap_or("open-project");
    let flag = state.register_job(job)?;
    let result = scan_folder(state,root_path,mode,check_installed,&flag,None);
    state.finish_job(job);
    result
}

fn scan_folder(
    state:&DesktopState, root_path:&str, mode:&str, check_installed:bool,
    cancel:&CancellationFlag, channel:Option<tauri::ipc::Channel<ProgressEvent>>,
) -> Result<ProtocolEnvelope<ScanReport>,String> {
    let root = Path::new(root_path);
    if !root.is_dir() {
        return Err("Selected project folder does not exist or is not readable.".to_string());
    }
    let scan_mode = parse_scan_mode(mode)?;
    let mut store = state.open_storage()?;
    let project=philon_radar_engine::project_key_for_root(root).map_err(|e|e.to_string())?;
    let consent=if scan_mode==ScanMode::AuthorizedOnline { philon_radar_engine::portfolio::consent(&store,&project) }else{None};
    let live=consent.as_ref().map(|policy|philon_radar_engine::live::Live::saved(&state.db_path, policy, cancel, true));
    let options = RepositoryScanOptions {
        root,
        mode: scan_mode,
        check_installed,
        destination: OSV_API_DESTINATION,
        consent_policy: consent.as_ref(),
        lookup: live.as_ref().map(|client|client as &dyn philon_radar_core::AdvisoryLookup),
        storage: Some(&mut store),
        cancel,
    };
    let index = state.db_path.with_extension("osv.sqlite3");
    let envelope = philon_radar_engine::scan::scan_with_progress(
        options, (scan_mode==ScanMode::OfflineIndex).then_some(index.as_path()),
        |event| { if let Some(progress) = &channel { let _ = progress.send(event); } },
    ).map_err(|e| e.to_string())?;
    if envelope.payload.scan.is_sample || envelope.payload.scan.project_key != project {
        return Err("Unexpected scan identity. Reopen the selected folder.".into());
    }
    if envelope.status==philon_radar_core::EnvelopeStatus::Canceled {
        return Ok(envelope);
    }
    let existing_filters = store
        .get_project_preferences(&envelope.payload.scan.project_key)
        .map_err(|e| e.to_string())?
        .map(|p| p.filters_json)
        .unwrap_or_else(|| "{}".to_string());
    store
        .save_project_preferences(
            &envelope.payload.scan.project_key,
            mode_to_key(scan_mode),
            &existing_filters,
        )
        .map_err(|e| e.to_string())?;

    Ok(envelope)
}

pub fn load_project_snapshot_with_state(
    state: &DesktopState,
    project_key: &str,
) -> Result<LoadedProjectSnapshot, String> {
    let store = state.open_storage()?;
    let projects = store.list_projects().map_err(|e| e.to_string())?;
    let project = projects
        .into_iter()
        .find(|p| p.project_key == project_key)
        .ok_or_else(|| format!("Project '{project_key}' was not found."))?;
    let root_exists = store
        .get_local_root(project_key)
        .map_err(|e| e.to_string())?
        .map(|p| github::available(project_key,&p))
        .unwrap_or(false);
    let prefs = store
        .get_project_preferences(project_key)
        .map_err(|e| e.to_string())?;
    let snapshot = store
        .latest_good_scan(project_key)
        .map_err(|e| e.to_string())?;
    Ok(LoadedProjectSnapshot {
        project_key: project.project_key,
        display_name: project.display_name,
        root_exists,
        scan_mode: prefs
            .as_ref()
            .map(|p| p.scan_mode.clone())
            .unwrap_or_else(|| "local_only".to_string()),
        filters_json: prefs
            .map(|p| p.filters_json)
            .unwrap_or_else(|| "{}".to_string()),
        snapshot,
    })
}

pub fn relocate_project_with_state(
    state: &DesktopState,
    project_key: &str,
    new_root_path: &str,
) -> Result<DiscoveryPreview, String> {
    if project_key.starts_with("github_"){return Err("GitHub projects cannot be relocated to local folders.".into());}
    let new_root = Path::new(new_root_path);
    if !new_root.is_dir() {
        return Err("New project folder does not exist or is not a directory.".to_string());
    }
    let preview = discover_repository(new_root, DiscoveryLimits::default(), &CancellationFlag::new())
        .map_err(|e| e.to_string())?;
    let mut store = state.open_storage()?;
    let updated = store
        .relocate_project_root(project_key, new_root_path)
        .map_err(|e| e.to_string())?;
    if !updated {
        return Err(format!("Project '{project_key}' was not found."));
    }
    Ok(preview)
}

pub fn remove_project_with_state(state: &DesktopState, project_key: &str) -> Result<bool, String> {
    let mut store = state.open_storage()?;
    store.delete_project(project_key).map_err(|e| e.to_string())
}

pub fn save_project_filters_with_state(
    state: &DesktopState,
    project_key: &str,
    scan_mode: &str,
    filters_json: &str,
) -> Result<(), String> {
    let _ = parse_scan_mode(scan_mode)?;
    // Validate JSON payload before storing.
    serde_json::from_str::<serde_json::Value>(filters_json)
        .map_err(|e| format!("Invalid filters JSON: {e}"))?;
    let mut store = state.open_storage()?;
    store
        .save_project_preferences(project_key, scan_mode, filters_json)
        .map_err(|e| e.to_string())
}

pub fn get_project_filters_with_state(
    state: &DesktopState,
    project_key: &str,
) -> Result<Option<StoredProjectPreferences>, String> {
    let store = state.open_storage()?;
    store
        .get_project_preferences(project_key)
        .map_err(|e| e.to_string())
}

// Register before scheduling so an immediate Cancel reaches the worker.
// Keep cleanup on this side of the join, including failed reads and panics.
async fn run_job<T:Send+'static>(
    state: &DesktopState,
    id: String,
    work: impl FnOnce(&DesktopState,&CancellationFlag)->Result<T,String> + Send + 'static,
) -> Result<T,String> {
    let cancel=state.register_job(&id)?;
    let worker_state=state.clone();
    let result=tauri::async_runtime::spawn_blocking(move || work(&worker_state,&cancel)).await;
    state.finish_job(&id);
    result.map_err(|_| "The repository scan was interrupted.")?
}

mod commands {
    use super::*;
    #[tauri::command]
    pub async fn download_catalog(source:String,approved_origin:String)->Result<serde_json::Value,String>{
        tauri::async_runtime::spawn_blocking(move||philon_radar_engine::feeds::download(&source,&approved_origin))
            .await.map_err(|_|"Catalog download interrupted.")?
    }
    #[tauri::command]
    pub fn epss_catalog(raw:String)->Result<serde_json::Value,String>{philon_radar_engine::portfolio::epss(&raw)}
    #[tauri::command]
    pub fn kev_catalog(raw:String)->Result<serde_json::Value,String>{philon_radar_engine::portfolio::kev(&raw)}
    #[tauri::command]
    pub fn portfolio(state:tauri::State<'_,DesktopState>)->Result<Vec<philon_radar_engine::portfolio::Row>,String>{
        philon_radar_engine::portfolio::rows(&state.open_storage()?).map_err(|_|"Unable to read project history.".into())
    }
    #[tauri::command]
    pub fn review_snapshot_keys(state:tauri::State<'_,DesktopState>, key:String, scan_id:String)->Result<Vec<String>,String>{
        let store=state.open_storage()?;
        let env=store.latest_good_scan(&key).map_err(|_|"Cannot read this project.")?.ok_or("Scan the project first.")?;
        if env.scan_id!=scan_id || env.payload.scan.project_key!=key || env.payload.scan.is_sample ||
            env.payload.scan.mode!=ScanMode::AuthorizedOnline {
            return Err("This snapshot is no longer current. Rescan first.".into());
        }
        let preview=build_outbound_preview(OSV_API_DESTINATION,&env.payload.occurrences,None).map_err(|_|"Invalid destination.")?;
        Ok(preview.candidate_public_keys)
    }

    #[tauri::command]
    pub fn portfolio_consent(state:tauri::State<'_,DesktopState>,key:String,keys:Vec<String>)->Result<(),String>{
        let mut store=state.open_storage()?;
        if keys.is_empty(){
            store.revoke_consent_policy(&key,OSV_API_DESTINATION).map_err(|_|"Cannot revoke consent.")?;
        }else{
            let env=store.latest_good_scan(&key).map_err(|_|"No project.")?.ok_or("Scan the project first.")?;
            let preview=build_outbound_preview(OSV_API_DESTINATION,&env.payload.occurrences,None).map_err(|_|"Invalid destination.")?;
            if env.payload.scan.is_sample || env.payload.scan.project_key!=key || env.payload.scan.mode!=ScanMode::AuthorizedOnline || keys!=preview.candidate_public_keys{return Err("Project changed. Review the public keys again.".into())}
            store.save_consent_policy(&key,OSV_API_DESTINATION,"remembered",&keys.into_iter().collect()).map_err(|_|"Cannot save permissions.")?;
        }
        Ok(())
    }
    fn fetch_repository(state:&DesktopState,repo:github::Repository,cancel:&CancellationFlag,
        progress:tauri::ipc::Channel<ProgressEvent>)->Result<ProtocolEnvelope<ScanReport>,String>{
        let mut store=state.open_storage()?;
        let key=repo.key();
        let consent=philon_radar_engine::portfolio::consent(&store,&key);
        let live=consent.as_ref().map(|policy|philon_radar_engine::live::Live::saved(&state.db_path, policy, cancel, true));
        let env=philon_radar_engine::scan::scan_github(&repo,&mut store,cancel,consent.as_ref(),
            live.as_ref().map(|client|client as &dyn philon_radar_core::AdvisoryLookup),
            |event|{let _=progress.send(event);}).map_err(|e|e.to_string())?;
        if env.status!=philon_radar_core::EnvelopeStatus::Canceled {
            let filters=store.get_project_preferences(&key).map_err(|e|e.to_string())?
                .map_or_else(||"{}".into(),|p|p.filters_json);
            store.save_project_preferences(&key,"authorized_online",&filters).map_err(|e|e.to_string())?;
        }
        Ok(env)
    }

    #[tauri::command]
    pub async fn import_github(state:tauri::State<'_,DesktopState>,url:String,job_id:String,
        on_progress:tauri::ipc::Channel<ProgressEvent>)->Result<ProtocolEnvelope<ScanReport>,String>{
        let repo=github::Repository::parse(&url)?;
        run_job(&state,job_id,move |state,cancel|fetch_repository(state,repo,cancel,on_progress)).await
    }

    #[tauri::command]
    pub async fn refresh_project(
        state:tauri::State<'_,DesktopState>, key:String, job_id:String, check_installed:bool, scheduled_scan:Option<String>,
        on_progress:tauri::ipc::Channel<ProgressEvent>,
    )->Result<ProtocolEnvelope<ScanReport>,String>{
        run_job(&state,job_id,move |state,cancel|{
            let store=state.open_storage()?;
            let root=store.get_local_root(&key).map_err(|_|"Missing project.")?.ok_or("Missing project.")?;
            if key.starts_with("github_") {
                let repo=github::Repository::parse(&root)?;
                if scheduled_scan.is_some() || repo.key()!=key {return Err("Reopen the public repository to refresh it.".into());}
                if store.get_project_preferences(&key).map_err(|_|"Missing project settings.")?
                    .is_some_and(|p|p.scan_mode=="offline_index") {
                    let project=philon_radar_engine::scan::PreparedProject::read(Path::new(""),Some(&repo),cancel,|_,_,_,_|{})
                        .map_err(|e|e.to_string())?;
                    let mut store=store;
                    return project.scan(RepositoryScanOptions{
                        root:Path::new(""),mode:ScanMode::OfflineIndex,check_installed:false,destination:OSV_API_DESTINATION,
                        consent_policy:None,lookup:None,storage:Some(&mut store),cancel,
                    },Some(&state.db_path.with_extension("osv.sqlite3")),|event|{let _=on_progress.send(event);}).map_err(|e|e.to_string());
                }
                return fetch_repository(state,repo,cancel,on_progress);
            }
            if philon_radar_engine::project_key_for_root(Path::new(&root)).map_err(|_|"Root unavailable.")?!=key{return Err("Project root changed. Open the new location first.".into())}
            let prefs=store.get_project_preferences(&key).map_err(|_|"Missing project settings.")?;
            let mode=rescan_mode(prefs.as_ref().map(|p|p.scan_mode.as_str()))?;
            if let Some(id)=scheduled_scan.as_deref() {
                let probe=check_monitor(&store,key.clone(),id)?;
                let allowed=if mode=="authorized_online" {probe.due}
                    else {probe.changed && read_monitor(&store,key.clone())?.watch_lockfiles};
                if !allowed {return Err("Scheduled scan paused. Review the project and permissions.".into());}
            }
            let result=scan_folder(state,&root,mode,check_installed,cancel,Some(on_progress))?;
            if let Some(id)=scheduled_scan.filter(|_| !result.payload.scan.canceled && !cancel.is_canceled()) {
                notifications::completed(store,&result,&id);
            }
            Ok(result)
        }).await
    }
    #[tauri::command]
    pub async fn offline_index(state:tauri::State<'_,DesktopState>, operation:String,input:Option<String>,sha256:Option<String>)->Result<Vec<philon_radar_engine::offline::Preview>,String>{
        let path=state.db_path.with_extension("osv.sqlite3");
        tauri::async_runtime::spawn_blocking(move||philon_radar_engine::index_action(&path,&operation,input.as_deref().map(Path::new),sha256.as_deref())).await.map_err(|_|"Index job interrupted.")?
    }

    #[tauri::command]
    pub async fn remove_offline_feeds(
        state: tauri::State<'_, DesktopState>, ecosystem: String, digests: Vec<String>,
    ) -> Result<Vec<philon_radar_engine::offline::Preview>, String> {
        use philon_radar_core::{Clock, SystemClock};
        let path = state.db_path.with_extension("osv.sqlite3");
        tauri::async_runtime::spawn_blocking(move || {
            let mut index = philon_radar_engine::offline::Index::open(path)?;
            let now = SystemClock.now_epoch_secs();
            index.remove_ecosystem(&ecosystem, &digests, now)?;
            index.history(now)
        }).await.map_err(|_| "Index job interrupted.")?
    }

    #[tauri::command]
    pub async fn usage(state:tauri::State<'_,DesktopState>,project_key:String,package:String)->Result<philon_radar_local::usage::Review,String>{
        if project_key.starts_with("github_"){return Err("Usage review requires a local project.".into());}
        let root=state.open_storage()?.get_local_root(&project_key).map_err(|_|"Cannot load project.")?.ok_or("Select a saved project.")?;
        tauri::async_runtime::spawn_blocking(move||philon_radar_local::usage::review(Path::new(&root),&package,true)).await.map_err(|_|"Review interrupted.")?
    }

    #[tauri::command]
    pub fn sbom(scan:ScanReport, artifact:String, document:Option<serde_json::Value>)->Result<serde_json::Value,String>{
        match document {
            Some(doc)=>philon_radar_core::sbom::compare(&scan,&artifact,&doc),
            None=>philon_radar_core::sbom::export(&scan,&artifact),
        }
    }

    /// Restricted command returning application identity and version from the shared Rust core.
    #[tauri::command]
    pub fn get_app_info() -> AppInfo {
        app_info()
    }

    /// Runs a deterministic offline demo scan using the shared Rust engine.
    /// Demo state is isolated from real project history and never accepts arbitrary repo paths.
    #[tauri::command]
    pub fn demo_scan(
        case_id: String,
        retry_key: Option<String>,
    ) -> Result<ProtocolEnvelope<ScanReport>, String> {
        let parsed = DemoCaseId::from_str(&case_id).map_err(|e| e.to_string())?;
        let dir = resolve_fixtures_dir()?;
        run_demo_scan(&dir, parsed, retry_key.as_deref()).map_err(|e| e.to_string())
    }

    /// Compares two deterministic offline demo cases using the shared Rust engine.
    #[tauri::command]
    pub fn demo_compare(
        from_case: String,
        to_case: String,
    ) -> Result<ProtocolEnvelope<ComparisonReport>, String> {
        let from_id = DemoCaseId::from_str(&from_case).map_err(|e| e.to_string())?;
        let to_id = DemoCaseId::from_str(&to_case).map_err(|e| e.to_string())?;
        let dir = resolve_fixtures_dir()?;
        run_demo_compare(&dir, from_id, to_id).map_err(|e| e.to_string())
    }

    /// Runs bounded read-only repository discovery on an explicitly selected folder handle.
    #[tauri::command]
    pub fn discover_project(root_path: String) -> Result<DiscoveryPreview, String> {
        discover_repository(
            Path::new(&root_path),
            DiscoveryLimits::default(),
            &CancellationFlag::new(),
        )
        .map_err(|e| e.to_string())
    }

    /// Scans a real repository locally (or previews incomplete online state when no client exists).
    #[tauri::command]
    pub fn scan_project(
        root_path: String,
        mode: String,
        check_installed: bool,
    ) -> Result<ProtocolEnvelope<ScanReport>, String> {
        let scan_mode = parse_scan_mode(&mode)?;
        let cancel = CancellationFlag::new();
        run_repository_scan(RepositoryScanOptions {
            root: Path::new(&root_path),
            mode: scan_mode,
            check_installed,
            destination: OSV_API_DESTINATION,
            consent_policy: None,
            lookup: None,
            storage: None,
            cancel: &cancel,
        })
        .map_err(|e| e.to_string())
    }

    /// Previews exact public lookup tuples and excluded entries before any outbound request.
    #[tauri::command]
    pub fn preview_outbound_consent(
        root_path: String,
        destination: Option<String>,
    ) -> Result<OutboundPreview, String> {
        let cancel = CancellationFlag::new();
        let envelope = run_repository_scan(RepositoryScanOptions {
            root: Path::new(&root_path),
            mode: ScanMode::LocalOnly,
            check_installed: false,
            destination: OSV_API_DESTINATION,
            consent_policy: None,
            lookup: None,
            storage: None,
            cancel: &cancel,
        })
        .map_err(|e| e.to_string())?;
        let target_dest = destination.as_deref().unwrap_or(OSV_API_DESTINATION);
        build_outbound_preview(target_dest, &envelope.payload.occurrences, None)
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub fn list_projects(state: tauri::State<'_, DesktopState>) -> Result<Vec<ProjectListItem>, String> {
        list_projects_with_state(&state)
    }

    #[tauri::command]
    pub fn choose_folder()->Result<Option<String>,String>{
        #[cfg(target_os="macos")]
        {
            use objc2_app_kit::{NSOpenPanel,NSModalResponseOK};
            let main=objc2::MainThreadMarker::new().ok_or("Open the folder chooser from the app window.")?;
            let panel=NSOpenPanel::openPanel(main);
            panel.setCanChooseDirectories(true);
            panel.setCanChooseFiles(false);
            panel.setAllowsMultipleSelection(false);
            if panel.runModal()!=NSModalResponseOK {return Ok(None);}
            Ok(panel.URL().and_then(|url|url.path()).map(|p|p.to_string()))
        }
        #[cfg(not(target_os="macos"))]
        Err("Paste the full path to your local folder.".into())
    }

    #[tauri::command]
    pub async fn open_project(
        state: tauri::State<'_, DesktopState>,
        root_path: String,
        mode: String,
        check_installed: bool,
        job_id: String,
        on_progress: tauri::ipc::Channel<ProgressEvent>,
    ) -> Result<ProtocolEnvelope<ScanReport>, String> {
        run_job(&state,job_id,move |state,cancel| {
            scan_folder(state,&root_path,rescan_mode(Some(&mode))?,check_installed,cancel,Some(on_progress))
        }).await
    }

    #[tauri::command]
    pub fn load_project_snapshot(
        state: tauri::State<'_, DesktopState>,
        project_key: String,
    ) -> Result<LoadedProjectSnapshot, String> {
        load_project_snapshot_with_state(&state, &project_key)
    }

    #[tauri::command]
    pub fn relocate_project(
        state: tauri::State<'_, DesktopState>,
        project_key: String,
        new_root_path: String,
    ) -> Result<DiscoveryPreview, String> {
        relocate_project_with_state(&state, &project_key, &new_root_path)
    }

    #[tauri::command]
    pub fn remove_project(
        state: tauri::State<'_, DesktopState>,
        project_key: String,
    ) -> Result<bool, String> {
        remove_project_with_state(&state, &project_key)
    }

    #[tauri::command]
    pub fn cancel_scan(state: tauri::State<'_, DesktopState>, job_id: String) -> bool {
        state.cancel_job(&job_id)
    }

    #[tauri::command]
    pub fn save_project_filters(
        state: tauri::State<'_, DesktopState>,
        project_key: String,
        scan_mode: String,
        filters_json: String,
    ) -> Result<(), String> {
        save_project_filters_with_state(&state, &project_key, &scan_mode, &filters_json)
    }

    #[tauri::command]
    pub fn get_project_filters(
        state: tauri::State<'_, DesktopState>,
        project_key: String,
    ) -> Result<Option<StoredProjectPreferences>, String> {
        get_project_filters_with_state(&state, &project_key)
    }

    #[tauri::command]
    pub fn build_upgrade_plan(report: ScanReport) -> UpgradePlan {
        core_build_upgrade_plan(&report, None, None)
    }

    #[tauri::command]
    pub fn project_trend(state: tauri::State<'_, DesktopState>, project_key: String) -> Result<Vec<serde_json::Value>, String> {
        state.open_storage()?.trend(&project_key).map_err(|_| "Cannot read scan history.".into())
    }

    #[tauri::command]
    pub fn project_history(state:tauri::State<'_,DesktopState>,project_key:String)->Result<Vec<StoredScanSummary>,String>{
        state.open_storage()?.list_scans(&project_key).map_err(|_|"Cannot list project scans.".into())
    }

    #[tauri::command]
    pub fn compare_snapshots(
        state: tauri::State<'_, DesktopState>,
        baseline_scan_id: String,
        target_scan_id: String,
        baseline_label: String,
        target_label: String,
    ) -> Result<ComparisonReport, String> {
        let store = state.open_storage()?;
        compare_persisted_snapshots(
            &store,
            &baseline_scan_id,
            &target_scan_id,
            &baseline_label,
            &target_label,
        )
        .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub fn save_review_decision(
        state: tauri::State<'_, DesktopState>,
        decision: ReviewDecision,
    ) -> Result<(), String> {
        let mut store = state.open_storage()?;
        store.save_review_decision(&decision).map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub fn renew_review_decision(
        state: tauri::State<'_, DesktopState>,
        decision_id: String,
        new_expires_at: String,
        actor: String,
        now_iso: String,
    ) -> Result<bool, String> {
        let mut store = state.open_storage()?;
        store
            .renew_review_decision(&decision_id, &new_expires_at, &actor, &now_iso)
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub fn revoke_review_decision(
        state: tauri::State<'_, DesktopState>,
        decision_id: String,
        actor: String,
        now_iso: String,
    ) -> Result<bool, String> {
        let mut store = state.open_storage()?;
        store
            .revoke_review_decision(&decision_id, &actor, &now_iso)
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub fn list_review_decisions(
        state: tauri::State<'_, DesktopState>,
        project_key: String,
    ) -> Result<Vec<ReviewDecision>, String> {
        let store = state.open_storage()?;
        store.list_review_decisions(&project_key).map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub fn list_decision_audit(
        state: tauri::State<'_, DesktopState>,
        decision_id: String,
    ) -> Result<Vec<DecisionAuditEntry>, String> {
        let store = state.open_storage()?;
        store.list_decision_audit(&decision_id).map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub fn get_monitor_settings(state: tauri::State<'_, DesktopState>,project_key:String) -> Result<MonitorSettings,String>{
        read_monitor(&state.open_storage()?,project_key)
    }

    pub(super) fn read_monitor(store:&Storage,project_key:String)->Result<MonitorSettings,String>{
        let raw=store.get_setting(&format!("monitor:{project_key}")).map_err(|_|"Settings unavailable.")?;
        let Some(raw)=raw else {return Ok(MonitorSettings{project_key,..Default::default()})};
        let settings:MonitorSettings=serde_json::from_str(&raw).map_err(|_|"Invalid monitor settings.")?;
        if settings.project_key!=project_key{return Err("Project mismatch.".into());}
        Ok(settings)
    }

    fn check_monitor(store:&Storage,key:String,id:&str)->Result<philon_radar_engine::monitor::MonitorProbe,String>{
        use philon_radar_core::{Clock,SystemClock};
        let settings=read_monitor(store,key)?;
        philon_radar_engine::monitor::probe(store,&settings,id,SystemClock.now_epoch_secs())
    }

    #[tauri::command]
    pub async fn monitor_probe(state:tauri::State<'_,DesktopState>,project_key:String,scan_id:String,confirm_change:Option<bool>)
        ->Result<philon_radar_engine::monitor::MonitorProbe,String>{
        let state=state.inner().clone();
        tauri::async_runtime::spawn_blocking(move||{
            let store=state.open_storage()?;
            let mut probe=check_monitor(&store,project_key.clone(),&scan_id)?;
            probe.notice=notifications::probe_notice(store,&project_key,&scan_id,probe.changed,confirm_change.unwrap_or(false));
            Ok(probe)
        })
            .await.map_err(|_|"Monitoring interrupted.")?
    }

    #[tauri::command]
    pub fn update_monitor_settings(
        state: tauri::State<'_, DesktopState>,
        settings: MonitorSettings,
    ) -> Result<(), String> {
        let mut store = state.open_storage()?;
        let key = format!("monitor:{}", settings.project_key);
        let json = serde_json::to_string(&settings).map_err(|e| e.to_string())?;
        store.set_setting(&key, &json).map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub fn clear_advisory_cache(state: tauri::State<'_, DesktopState>) -> Result<usize, String> {
        let mut store = state.open_storage()?;
        store.clear_advisory_cache().map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub fn apply_scan_retention(
        state: tauri::State<'_, DesktopState>,
        project_key: String,
        keep_latest: usize,
    ) -> Result<usize, String> {
        let mut store = state.open_storage()?;
        store
            .apply_scan_retention(&project_key, keep_latest)
            .map_err(|e| e.to_string())
    }

    #[tauri::command]
    pub fn reset_app_settings(state: tauri::State<'_, DesktopState>) -> Result<usize, String> {
        let mut store = state.open_storage()?;
        store.clear_settings().map_err(|e| e.to_string())
    }

    /// Validates an external URL (strictly https://, no tracking params) before deliberate open.
    #[tauri::command]
    pub fn open_external_url(url: String) -> Result<String, String> {
        validate_external_url(&url)
    }
    #[tauri::command]
    pub fn list_ai_profiles(state: tauri::State<'_, DesktopState>) -> Result<Vec<AiProfileSummary>, String> {
        let reg = state
            .ai_registry
            .lock()
            .map_err(|_| "AI registry unavailable".to_string())?;
        Ok(reg.summarize(state.ai_secrets.as_ref()))
    }

    #[tauri::command]
    pub async fn provider_vault(state:tauri::State<'_,DesktopState>,profile_id:String,base_url:String,operation:String)->Result<(),String>{
        let state=state.inner().clone();
        tauri::async_runtime::spawn_blocking(move||{
            let profile=state.ai_registry.lock().map_err(|_|"AI registry unavailable.")?
                .get_profile(&profile_id).map_err(|_|"Unknown provider.")?;
            if !profile.enabled || profile.base_url!=base_url {
                return Err("Save the displayed profile before accessing the OS vault.".into());
            }
            philon_radar_ai::vault::provider_vault(&profile,state.ai_secrets.as_ref(),&operation)
                .map_err(|e|e.to_string())
        }).await.map_err(|_|"Vault request interrupted.")?
    }

    #[tauri::command]
    pub fn configure_session_provider(state:tauri::State<'_,DesktopState>,profile_id:String,base_url:String,model_id:String,raw_secret:String)->Result<(),String>{
        let mut registry=state.ai_registry.lock().map_err(|_|"AI registry unavailable.")?;
        let mut profile=registry.get_profile(&profile_id).map_err(|_|"Unknown provider.")?;
        profile.base_url=base_url;
        profile.model_id=model_id;
        profile.enabled=true;
        registry.save_profile(profile).map_err(|_|"Invalid provider origin.")?;
        if !raw_secret.is_empty(){
            registry.set_secret_for_profile(&profile_id,raw_secret,state.ai_secrets.as_ref()).map_err(|_|"Key rejected.")?;
        }
        Ok(())
    }

    #[tauri::command]
    pub async fn test_saved_origin(state:tauri::State<'_,DesktopState>,profile_id:String,base_url:String)->Result<(),String>{
        let state=state.inner().clone();
        tauri::async_runtime::spawn_blocking(move||{
            let registry=state.ai_registry.lock().map_err(|_|"AI registry unavailable.")?;
            let profile=registry.get_profile(&profile_id).map_err(|_|"Unknown provider.")?;
            if !profile.enabled || profile.base_url!=base_url{return Err("Save the displayed origin before testing.".to_string())}
            registry.test_connection(&profile_id,state.ai_secrets.as_ref(),&UreqAiTransport,&CancellationHandle::new())
                .map(|_|()).map_err(|e|match e {
                    philon_radar_ai::AiError::MissingCredentials(_)=>"No session key. Save a key or explicitly load it from the vault.",
                    philon_radar_ai::AiError::OriginMismatch(_)=>"The saved key belongs to another origin.",
                    philon_radar_ai::AiError::AuthDenied(_)=>"Provider rejected this key.",
                    philon_radar_ai::AiError::RateLimited=>"Provider rate limit reached.",
                    philon_radar_ai::AiError::Timeout(_)=>"Connection timed out.",
                    _=>"Unable to verify the configured provider endpoint.",
                }.to_string())
        }).await.map_err(|_|"Connection test interrupted.")?
    }

    #[tauri::command]
    pub fn save_ai_profile(
        state: tauri::State<'_, DesktopState>,
        profile: ProviderProfile,
    ) -> Result<Vec<AiProfileSummary>, String> {
        let mut reg = state
            .ai_registry
            .lock()
            .map_err(|_| "AI registry unavailable".to_string())?;
        reg.save_profile(profile).map_err(|e| e.to_string())?;
        Ok(reg.summarize(state.ai_secrets.as_ref()))
    }

    #[tauri::command]
    pub fn set_ai_secret(
        state: tauri::State<'_, DesktopState>,
        profile_id: String,
        raw_secret: String,
    ) -> Result<Vec<AiProfileSummary>, String> {
        let reg = state
            .ai_registry
            .lock()
            .map_err(|_| "AI registry unavailable".to_string())?;
        reg.set_secret_for_profile(&profile_id, raw_secret, state.ai_secrets.as_ref())
            .map_err(|e| e.to_string())?;
        Ok(reg.summarize(state.ai_secrets.as_ref()))
    }

    #[tauri::command]
    pub fn delete_ai_secret(
        state: tauri::State<'_, DesktopState>,
        profile_id: String,
    ) -> Result<Vec<AiProfileSummary>, String> {
        state
            .ai_secrets
            .delete_secret(&profile_id)
            .map_err(|e| e.to_string())?;
        let reg = state
            .ai_registry
            .lock()
            .map_err(|_| "AI registry unavailable".to_string())?;
        Ok(reg.summarize(state.ai_secrets.as_ref()))
    }

    #[tauri::command]
    pub fn test_ai_connection(
        state: tauri::State<'_, DesktopState>,
        profile_id: String,
    ) -> Result<ConnectionTestResult, String> {
        let reg = state
            .ai_registry
            .lock()
            .map_err(|_| "AI registry unavailable".to_string())?;
        let transport = UreqAiTransport;
        let cancel = CancellationHandle::new();
        reg.test_connection(&profile_id, state.ai_secrets.as_ref(), &transport, &cancel)
            .map_err(|e| e.to_string())
    }


}

pub use commands::{
    apply_scan_retention, build_upgrade_plan, cancel_scan, clear_advisory_cache,
    compare_snapshots, delete_ai_secret, demo_compare, demo_scan, discover_project, get_app_info,
    get_monitor_settings, get_project_filters, list_ai_profiles, list_decision_audit,
    list_projects, list_review_decisions, load_project_snapshot, open_external_url, open_project,
    preview_outbound_consent, relocate_project,
    remove_project, renew_review_decision, reset_app_settings, revoke_review_decision,
    save_ai_profile, save_project_filters, save_review_decision, scan_project,
    set_ai_secret, test_ai_connection, update_monitor_settings,
};

/// Builds and runs the Tauri 2 desktop application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri::Manager;
    tauri::Builder::default()
        .manage(network::Network::default())
        .on_window_event(|window,event| {
            if window.label()=="main" && matches!(event,tauri::WindowEvent::CloseRequested{..}|tauri::WindowEvent::Destroyed){
                window.state::<network::Network>().clear();
            }
        })
        .on_page_load(|webview,load| {
            if webview.label()=="main" && matches!(load.event(),tauri::webview::PageLoadEvent::Started){
                webview.state::<network::Network>().clear();
            }
        })
        .setup(|_| {
            #[cfg(target_os = "macos")]
            {
                use objc2::{AllocAnyThread, MainThreadMarker};
                use objc2_app_kit::{NSApplication, NSImage};
                use objc2_foundation::NSData;

                let main = MainThreadMarker::new().ok_or("Dock icon requires the main thread")?;
                let data = NSData::with_bytes(include_bytes!("../icons/icon.icns"));
                let icon = NSImage::initWithData(NSImage::alloc(), &data).ok_or("Invalid Dock icon")?;
                // SAFETY: AppKit receives a live, non-null image on the main thread.
                unsafe { NSApplication::sharedApplication(main).setApplicationIconImage(Some(&icon)) };
            }
            Ok(())
        })
        .manage(DesktopState::default())
        .invoke_handler(tauri::generate_handler![
            network::network_available,network::network_start,network::network_control,
            setup::prepare_project,setup::scan_prepared,
            commands::import_github,commands::usage,
            commands::review_snapshot_keys,
            commands::download_catalog,commands::epss_catalog,commands::kev_catalog,commands::portfolio,commands::portfolio_consent,commands::refresh_project,
            commands::sbom,
            commands::offline_index,
            commands::remove_offline_feeds,
            commands::get_app_info,
            commands::discover_project,
            commands::scan_project,
            commands::preview_outbound_consent,
            commands::list_projects,
            commands::choose_folder,commands::open_project,
            commands::load_project_snapshot,
            commands::relocate_project,
            commands::remove_project,
            commands::cancel_scan,
            commands::save_project_filters,
            commands::get_project_filters,
            upgrades::review_upgrade,commands::build_upgrade_plan,
            commands::project_trend,
            commands::project_history,
            commands::compare_snapshots,
            commands::save_review_decision,
            commands::renew_review_decision,
            commands::revoke_review_decision,
            commands::list_review_decisions,
            commands::list_decision_audit,
            reports::compare_replacement,reports::review_summaries,
            reports::preview_report_export,
            reports::write_report_export,
            notifications::request_notifications,commands::monitor_probe,commands::get_monitor_settings,
            commands::update_monitor_settings,
            commands::clear_advisory_cache,
            commands::apply_scan_retention,
            commands::reset_app_settings,
            commands::open_external_url,advisory_link::open_advisory_detail,
            patch_prompt::dependency_patch_prompt,
            commands::list_ai_profiles,
            commands::provider_vault,commands::configure_session_provider,commands::test_saved_origin,
            commands::save_ai_profile,
            commands::set_ai_secret,
            commands::delete_ai_secret,
            commands::test_ai_connection,
            assistant::preview_ai_action,assistant::cancel_ai_action,
            assistant::run_ai_action
        ])
        .run(tauri::generate_context!())
        .expect("error while running Dependency Radar desktop application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn rescan_uses_osv_for_legacy_preferences_without_granting_permission() {
        for saved in [None,Some("local_only"),Some("authorized_online")] {
            assert_eq!(rescan_mode(saved).unwrap(),"authorized_online");
        }
        assert_eq!(rescan_mode(Some("offline_index")).unwrap(),"offline_index");
        assert!(rescan_mode(Some("invalid")).is_err());
        let dir=tempdir().unwrap();
        let state=DesktopState::with_db_path(dir.path().join("desktop.sqlite3"));
        let root=dir.path().join("web");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("package-lock.json"),include_str!("../../../../fixtures/npm/v2-no-double-count/package-lock.json")).unwrap();
        let env=open_project_with_state(&state,root.to_str().unwrap(),rescan_mode(Some("local_only")).unwrap(),false,None).unwrap();
        assert_eq!(env.coverage.checked_count,0);
        assert_eq!(env.coverage.unresolved_count,1);
        assert_eq!(env.coverage.not_requested_count,0);
        assert!(philon_radar_engine::portfolio::consent(&state.open_storage().unwrap(),&env.payload.scan.project_key).is_none());
    }

    #[test]
    fn get_app_info_command_matches_core() {
        let info = get_app_info();
        assert_eq!(info, app_info());
        assert_eq!(info.brand.display_name, "Dependency Radar");
        assert_eq!(info.brand.namespace, "philon-radar");
    }

    #[test]
    fn demo_commands_return_isolated_sample_envelopes() {
        let b = demo_scan("B".to_string(), None).expect("case B scan");
        assert!(b.payload.scan.is_sample);
        assert_eq!(b.payload.counts.affected_routes, 1);

        let d = demo_scan("D".to_string(), None).expect("case D scan");
        assert_eq!(d.payload.counts.advisory_groups, None);
        assert!(!d.coverage.complete);

        let cmp = demo_compare("B".to_string(), "D".to_string()).expect("B vs D compare");
        assert!(!cmp.coverage.complete);
        assert_eq!(
            cmp.payload.overall_outcome,
            philon_radar_core::ComparisonOutcome::Unverified
        );
    }

    #[test]
    fn demo_scan_rejects_unknown_case() {
        let err = demo_scan("Z".to_string(), None).unwrap_err();
        assert!(err.contains("Invalid demo case"));
    }

    #[test]
    fn pnpm_project_preserves_both_peer_routes_and_source_selection() {
        let dir = tempdir().unwrap();
        let state = DesktopState::with_db_path(dir.path().join("desktop.sqlite3"));
        let root = dir.path().join("web");
        fs::create_dir(&root).unwrap();
        fs::write(
            root.join("pnpm-lock.yaml"),
            include_str!("../../../../fixtures/pnpm/pnpm-lock.yaml"),
        ).unwrap();
        let env = open_project_with_state(&state, root.to_str().unwrap(), "local_only", false, None).unwrap();
        assert!(env.coverage.complete);
        let tree = philon_radar_core::build_dependency_tree(&env.payload, 100);
        let rows: Vec<_> = tree.nodes.iter().filter(|n| n.canonical_name == "shared").collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].occurrence_id, rows[1].occurrence_id);
        assert_ne!(rows[0].scope, rows[1].scope);
        assert_eq!(rows[0].source_locator.as_deref(), Some("pnpm-lock.yaml"));
        let graph = philon_radar_core::build_why_installed_graph(&env.payload, &rows[0].occurrence_id, 10, 40);
        assert_eq!(graph.paths.len(), 2);
        for row in rows {
            assert!(graph.paths.iter().any(|path| path.path_id == row.path_id));
        }
    }

    #[test]
    fn project_lifecycle_handles_open_vanished_root_relocate_filters_and_remove() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("desktop.sqlite3");
        let state = DesktopState::with_db_path(db_path);

        let repo_a = dir.path().join("repo-alpha");
        let repo_b = dir.path().join("repo-beta");
        fs::create_dir_all(&repo_a).unwrap();
        fs::write(
            repo_a.join("package.json"),
            r#"{"name":"alpha-app","dependencies":{"lodash":"4.17.20"}}"#,
        )
        .unwrap();
        fs::write(
            repo_a.join("package-lock.json"),
            r#"{"name":"alpha-app","lockfileVersion":3,"packages":{"":{"name":"alpha-app","dependencies":{"lodash":"4.17.20"}},"node_modules/lodash":{"version":"4.17.20"}}}"#,
        )
        .unwrap();

        let env = open_project_with_state(
            &state,
            repo_a.to_str().unwrap(),
            "local_only",
            false,
            Some("job-1"),
        )
        .unwrap();
        let key = env.payload.scan.project_key.clone();
        assert_eq!(env.coverage.checked_count, 0);
        assert!(env.coverage.not_requested_count > 0);
        assert_eq!(env.payload.counts.advisory_groups, None);

        save_project_filters_with_state(&state, &key, "local_only", r#"{"scope":"Runtime"}"#)
            .unwrap();
        let loaded = load_project_snapshot_with_state(&state, &key).unwrap();
        assert!(loaded.root_exists);
        assert_eq!(loaded.filters_json, r#"{"scope":"Runtime"}"#);

        // Vanished root is surfaced honestly as root_exists = false.
        fs::rename(&repo_a, &repo_b).unwrap();
        let list = list_projects_with_state(&state).unwrap();
        assert_eq!(list.len(), 1);
        assert!(!list[0].root_exists);

        // Relocate rejects missing folder and succeeds with valid replacement.
        assert!(relocate_project_with_state(&state, &key, "/nonexistent/path/xyz").is_err());
        let preview = relocate_project_with_state(&state, &key, repo_b.to_str().unwrap()).unwrap();
        assert!(preview
            .supported_files
            .iter()
            .any(|f| f.relative_path.ends_with("package-lock.json")));

        let list_after = list_projects_with_state(&state).unwrap();
        assert!(list_after[0].root_exists);

        // Active job cancellation flips the registered CancellationFlag.
        let flag = state.register_job("job-cancel").unwrap();
        assert!(state.register_job("overlap").is_err());
        assert!(state.cancel_job("job-cancel"));
        assert!(flag.is_canceled());
        state.finish_job("job-cancel");

        assert!(remove_project_with_state(&state, &key).unwrap());
        assert!(list_projects_with_state(&state).unwrap().is_empty());
    }
}
