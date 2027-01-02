use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use chrono::Utc;
use philon_radar_core::{
    authorize_outbound_keys, stable_id, Advisory, AdvisoryLookup, CoverageSummary,
    DiagnosticIssue, DiagnosticLevel, EnvelopeStatus, EvidenceState, Finding,
    LocalInstallationState, LocalObservationStatus, LookupCoverageStatus, LookupResult, ProjectConsentPolicy,
    ProgressEvent, ProgressStage, ProtocolEnvelope, QueryCoverageEntry, ReviewStatus, ScanCounts, ScanMetadata, ScanMode,
    ScanReport, SeverityValue, SourceClassification, SourceFreshness, SourceStatus,
    OSV_API_DESTINATION,
    PROTOCOL_SCHEMA_VERSION,
};
use philon_radar_local::{
    discover_repository, observe_installed_npm, read_bounded_file, CancellationFlag,
    DiscoveredFile, DiscoveryLimits, RecognizedFormat,
};
use philon_radar_parsers::{
    parse_gemfile_lock, parse_npm_workspace_lockfiles, parse_pnpm_lockfile, ParsedInventory, DEFAULT_MAX_PATHS_PER_TARGET,
};
use philon_radar_storage::Storage;
use sha2::{Digest, Sha256};

use crate::EngineError;

pub(crate) fn hash_str(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    format!("sha256:{}", hex::encode(hasher.finalize()))
}

pub fn project_key_for_root(root: &Path) -> Result<String, EngineError> {
    let canonical = fs::canonicalize(root)
        .map_err(|e| EngineError::Lookup(format!("Cannot access project root: {e}")))?;
    Ok(stable_id("proj", &[&canonical.to_string_lossy()]))
}

pub struct RepositoryScanOptions<'a> {
    pub root: &'a Path,
    pub mode: ScanMode,
    pub check_installed: bool,
    pub destination: &'a str,
    pub consent_policy: Option<&'a ProjectConsentPolicy>,
    pub lookup: Option<&'a dyn AdvisoryLookup>,
    pub storage: Option<&'a mut Storage>,
    pub cancel: &'a CancellationFlag,
}

pub(crate) fn read_inventory(
    mut read: impl FnMut(&str) -> Result<String,String>,
    project_key: &str,
    files: &[DiscoveredFile],
    cancel: &CancellationFlag,
    mut progress: impl FnMut(usize),
) -> (ParsedInventory, BTreeMap<String, String>) {
    let mut issues = Vec::new();
    // Group discovered npm manifests and lockfiles per workspace directory.
    let mut manifests_by_dir: BTreeMap<String, String> = BTreeMap::new();
    let mut lockfiles_by_dir: BTreeMap<String, String> = BTreeMap::new();
    let mut other = Vec::new();
    let mut adjacent: BTreeMap<String,BTreeMap<String,String>> = BTreeMap::new();
    let mut lockfile_hashes: BTreeMap<String, String> = BTreeMap::new();

    for (i, file) in files.iter().enumerate() {
        if cancel.is_canceled() { break; }
        if files.len() <= 20 || i % 20 == 0 { progress(i); }
        if cancel.is_canceled() { break; }
        let dir = file
            .relative_path
            .rsplit_once('/')
            .map(|(d, _)| d.to_string())
            .unwrap_or_else(|| ".".to_string());
        let content = match read(&file.relative_path) {
            Ok(c) => c,
            Err(err) => {
                issues.push(DiagnosticIssue {
                    code: "read_file_failed".to_string(),
                    level: DiagnosticLevel::Error,
                    message: format!("Skipped '{}': {err}", file.relative_path),
                    location: None,
                    retryable: false,
                });
                continue;
            }
        };
        match file.format {
            Some(RecognizedFormat::NpmLockfile) => {
                lockfile_hashes.insert(file.relative_path.clone(), hash_str(&content));
                lockfiles_by_dir.insert(dir, content);
            }
            Some(RecognizedFormat::NpmManifest) => {
                lockfile_hashes.insert(file.relative_path.clone(), hash_str(&content));
                manifests_by_dir.insert(dir, content);
            }
            Some(RecognizedFormat::RubyGemsLockfile | RecognizedFormat::PnpmLockfile) => {
                lockfile_hashes.insert(file.relative_path.clone(), hash_str(&content));
                let parsed = if file.format == Some(RecognizedFormat::PnpmLockfile) {
                    parse_pnpm_lockfile(project_key, &content, &file.relative_path)
                } else {
                    parse_gemfile_lock(project_key, &content, &file.relative_path)
                };
                other.push(parsed);
            }
            Some(_) => {
                lockfile_hashes.insert(file.relative_path.clone(),hash_str(&content));
                let name=file.relative_path.rsplit('/').next().unwrap();
                adjacent.entry(dir).or_default().insert(name.into(),content);
            }
            None => {}
        }
    }
    if !cancel.is_canceled() { progress(files.len()); }
    let mut members = Vec::new();
    let mut nested_cargo = BTreeSet::new();
    for (dir, files) in &adjacent {
        if let Some(manifest) = files.get("Cargo.toml").filter(|_| !files.contains_key("Cargo.lock")) {
            let mut ancestor=dir.as_str();
            while ancestor!="." {
                ancestor=ancestor.rsplit_once('/').map_or(".", |(a,_)|a);
                if adjacent.get(ancestor).is_some_and(|f|f.contains_key("Cargo.lock")){
                    let rel=if ancestor=="."{dir.as_str()}else{&dir[ancestor.len()+1..]};
                    nested_cargo.insert(dir.clone());
                    members.push((ancestor.to_string(),format!("{rel}/Cargo.toml"),manifest.clone()));
                    break;
                }
            }
        }
    }
    for (dir,path,text) in members {
        adjacent.entry(dir).or_default().insert(path,text);
    }
    let mut workspace_budget=64*1024*1024;
    let mut inherited = BTreeMap::new();
    let mut workspaces = BTreeMap::new();
    for (base, group) in &adjacent {
        let Some(work) = group.get("go.work") else {continue;};
        for member in philon_radar_parsers::go_workspace_members(work) {
            let target = member.map(|name| match (base.as_str(),name.as_str()) {
                (_, ".") => base.clone(), (".", _) => name, _ => format!("{base}/{name}"),
            });
            match target {
                Some(dir) if adjacent.get(&dir).is_some_and(|m|m.contains_key("go.mod")) => {
                    if &dir!=base && !adjacent[&dir].contains_key("go.work") {
                        inherited.insert(dir,base.clone());
                    }
                }
                _ => issues.push(DiagnosticIssue {
                    code:"go_workspace_member".into(),level:DiagnosticLevel::Error,
                    message:"Missing or unsupported Go workspace member. Check go.work against discovered go.mod files.".into(),
                    location:None,retryable:false,
                }),
            }
        }
        workspaces.insert(base.clone(),work.clone());
    }
    for (dir,mut group) in adjacent {
        if cancel.is_canceled() { break; }
        if let Some(work)=inherited.get(&dir).and_then(|base|workspaces.get(base)) {
            if work.len() > workspace_budget {
                group.remove("go-build-list.json");
                issues.push(DiagnosticIssue{code:"go_workspace_limit".into(),level:DiagnosticLevel::Error,
                    message:"Go workspace expansion exceeded the 64 MiB limit.".into(),location:None,retryable:false});
            } else {
                workspace_budget-=work.len();
                group.insert("member:go.work".into(),work.clone());
            }
        }
        if group.contains_key("yarn.lock") {
            if let Some(manifest)=manifests_by_dir.get(&dir) {
                group.insert("package.json".into(),manifest.clone());
            }
        }
        for (manifest,lock) in [("Cargo.toml","Cargo.lock"),("composer.json","composer.lock"),("pyproject.toml","poetry.lock"),("go.sum","go.mod"),("pubspec.yaml","pubspec.lock")] {
            if group.contains_key(manifest)&&!group.contains_key(lock)
                && !(manifest=="Cargo.toml" && nested_cargo.contains(&dir))
                && !(manifest=="pyproject.toml" && (group.contains_key("uv.lock")
                    || group.keys().any(|name| philon_radar_core::is_pylock_filename(name)))) {
                issues.push(DiagnosticIssue{code:"missing_resolution".into(),level:DiagnosticLevel::Error,message:format!("Missing resolution for {manifest}. Selected versions are unknown."),location:None,retryable:false});
            }
        }
        other.extend(philon_radar_parsers::parse_adjacent(project_key,&dir,&group));
    }

    // An importer already accounts for its manifest. Keep independent npm locks.
    for parsed in &other {
        for occ in &parsed.occurrences {
            if occ.ecosystem == "npm" && occ.relative_locator.is_empty()
                && !lockfiles_by_dir.contains_key(&occ.workspace)
            {
                manifests_by_dir.remove(&occ.workspace);
            }
        }
    }
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    dirs.extend(manifests_by_dir.keys().cloned());
    dirs.extend(lockfiles_by_dir.keys().cloned());

    let mut inputs: Vec<(String, Option<String>, Option<String>)> = Vec::new();
    for dir in dirs {
        if cancel.is_canceled() { break; }
        let lock_rel = if dir == "." {
            "package-lock.json".to_string()
        } else {
            format!("{dir}/package-lock.json")
        };
        inputs.push((
            lock_rel,
            manifests_by_dir.remove(&dir),
            lockfiles_by_dir.remove(&dir),
        ));
    }

    let borrowed: Vec<(&str, Option<&str>, Option<&str>)> = inputs
        .iter()
        .map(|(p, m, l)| (p.as_str(), m.as_deref(), l.as_deref()))
        .collect();

    let mut inventory = parse_npm_workspace_lockfiles(project_key, &borrowed);
    let mut versions = BTreeSet::new();
    if !inputs.is_empty() || other.is_empty() {
        versions.insert(inventory.parser_version.clone());
    }
    inventory.issues.extend(issues);
    for parsed in other {
        versions.insert(parsed.parser_version);
        inventory.issues.extend(parsed.issues);
        inventory.root_id = inventory.root_id.or(parsed.root_id);
        inventory.occurrences.extend(parsed.occurrences);
        inventory.edges.extend(parsed.edges);
        inventory.reverse_edges.extend(parsed.reverse_edges);
    }
    inventory.parser_version = versions.into_iter().collect::<Vec<_>>().join(", ");
    (inventory, lockfile_hashes)
}

/// Executes a bounded read-only repository scan across discovery, lockfile parsing,
/// optional local drift observation, strict outbound consent gating, and optional SQLite storage.
/// Demo fixture mode is strictly rejected here to keep samples isolated from real scans.
pub fn run_repository_scan(
    opts: RepositoryScanOptions<'_>,
) -> Result<ProtocolEnvelope<ScanReport>, EngineError> {
    scan_with_progress(opts, None, |_| {})
}

pub fn scan_with_index(opts: RepositoryScanOptions<'_>, db: &Path) -> Result<ProtocolEnvelope<ScanReport>, EngineError> {
    scan_with_progress(opts, Some(db), |_| {})
}

/// Emit measured, per-stage counts only. No package names, paths or source data
/// cross the progress channel.
pub fn scan_with_progress(
    opts: RepositoryScanOptions<'_>,
    index_path: Option<&Path>,
    send: impl FnMut(ProgressEvent),
) -> Result<ProtocolEnvelope<ScanReport>, EngineError> {
    scan_source(opts,index_path,None,None,send)
}

pub fn scan_github(
    repo:&crate::github::Repository,
    store:&mut Storage,
    cancel:&CancellationFlag,
    consent_policy:Option<&ProjectConsentPolicy>,
    lookup:Option<&dyn AdvisoryLookup>,
    send:impl FnMut(ProgressEvent),
) -> Result<ProtocolEnvelope<ScanReport>,EngineError> {
    scan_source(RepositoryScanOptions{
        root:Path::new(""), mode:ScanMode::AuthorizedOnline,check_installed:false,
        destination:OSV_API_DESTINATION,consent_policy,lookup,storage:Some(store),cancel,
    },None,Some(repo),None,send)
}

/// A single in-memory inventory for source selection. It has no scan history or network authority.
pub struct PreparedProject {
    pub key: String,
    pub preview: philon_radar_local::DiscoveryPreview,
    pub inventory: ParsedInventory,
    pub lockfile_hashes: BTreeMap<String, String>,
    github_url: Option<String>,
}

impl PreparedProject {
    pub fn read(root:&Path, github:Option<&crate::github::Repository>,cancel:&CancellationFlag,
        mut report:impl FnMut(ProgressStage,usize,Option<usize>,&str)) -> Result<Self,EngineError> {
        let project_key=match github { Some(repo)=>repo.key(),None=>project_key_for_root(root)? };
        let limits = DiscoveryLimits::default();
        let (preview,mut remote_files) = if let Some(repo)=github {
            report(ProgressStage::Discovering,0,None,"Reading the public GitHub tree");
            let data=repo.download(cancel,|n,total|report(ProgressStage::Discovering,n,Some(total),"Downloading dependency files from GitHub"))
                .map_err(EngineError::Github)?;
            (data.preview,Some(data.files))
        }else{
            report(ProgressStage::Discovering, 0, None, "Looking for dependency files");
            (discover_repository(root, limits, cancel)
                .map_err(|e| EngineError::Lookup(e.to_string()))?,None)
        };
        let (inventory, lockfile_hashes) = read_inventory(
            |path| match &mut remote_files {
                Some(files)=>files.remove(path).ok_or_else(||"Missing remote dependency file".into()),
                None=>read_bounded_file(root,path,limits.max_file_bytes).map_err(|e|e.to_string()),
            }, &project_key, &preview.supported_files,
            cancel, |read| report(ProgressStage::Parsing, read, Some(preview.supported_files.len()), "Reading dependency files"),
        );
        Ok(Self{key:project_key, preview, inventory, lockfile_hashes,github_url:github.map(|r|r.url())})
    }

    pub fn outbound(&self)->Result<philon_radar_core::OutboundPreview,EngineError>{
        philon_radar_core::build_outbound_preview(OSV_API_DESTINATION,&self.inventory.occurrences,None)
            .map_err(|e|EngineError::Lookup(e.to_string()))
    }

    pub fn scan(self, opts:RepositoryScanOptions<'_>, index:Option<&Path>,send:impl FnMut(ProgressEvent))
        ->Result<ProtocolEnvelope<ScanReport>,EngineError>{
        let github=self.github_url.as_deref().map(crate::github::Repository::parse).transpose().map_err(EngineError::Github)?;
        if github.is_some() && opts.check_installed {
            return Err(EngineError::Github("Installed metadata requires a local folder.".into()));
        }
        scan_source(opts,index,github.as_ref(),Some(self),send)
    }
}

fn scan_source(
    opts:RepositoryScanOptions<'_>,index_path:Option<&Path>,github:Option<&crate::github::Repository>,
    prepared:Option<PreparedProject>,
    mut send:impl FnMut(ProgressEvent),
) -> Result<ProtocolEnvelope<ScanReport>,EngineError>{

    if index_path.is_some() && (opts.mode != ScanMode::OfflineIndex || opts.lookup.is_some()) {
        return Err(EngineError::Lookup("Use offline-index mode without a second source.".into()));
    }
    if opts.mode == ScanMode::DemoFixture {
        return Err(EngineError::FixtureFallbackForbidden);
    }

    let started_at = Utc::now().to_rfc3339();
    let project_key = match github { Some(repo)=>repo.key(),None=>project_key_for_root(opts.root)? };
    let scan_id = stable_id("scan", &[&project_key, &started_at]);
    let request_id = stable_id("req", &[&scan_id]);

    let mut sequence = 0;
    let mut report = |stage, completed: usize, total: Option<usize>, message: &str| {
        sequence += 1;
        send(ProgressEvent {
            schema_version: PROTOCOL_SCHEMA_VERSION.into(),
            request_id: request_id.clone(),
            scan_id: scan_id.clone(),
            sequence,
            stage,
            completed: completed as u64,
            total: total.map(|n| n as u64),
            message: message.into(),
        });
    };
    let prepared = match prepared {
        Some(data) => data,
        None => PreparedProject::read(opts.root,github,opts.cancel,&mut report)?,
    };
    if prepared.key != project_key {return Err(EngineError::Lookup("Project changed. Add the project again.".into()));}
    let PreparedProject { preview, mut inventory, lockfile_hashes, .. } = prepared;
    let mut issues: Vec<DiagnosticIssue> = preview.issues.clone();

    if preview.canceled || opts.cancel.is_canceled() {
        report(ProgressStage::Canceled, 0, None, "Scan canceled");
        let ended_at = Utc::now().to_rfc3339();
        return Ok(canceled_envelope(
            request_id,
            scan_id,
            project_key,
            preview.root_display_name,
            opts.mode,
            started_at,
            ended_at,
            issues,
        ));
    }

    issues.append(&mut inventory.issues);
    for file in &preview.unavailable_entries {
        if file.format.is_some() {
            issues.push(DiagnosticIssue {
                code: "dependency_file_unavailable".into(),
                level: DiagnosticLevel::Error,
                message: "Could not read dependency file. Check file access and the 16 MiB size limit.".into(),
                location: philon_radar_core::RelativeSourceLocation::new(&file.relative_path, None, None, None).ok(),
                retryable: true,
            });
        }
    }
    let mut scope = inventory.occurrences.iter().map(|o| o.ecosystem.as_str())
        .collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(", ");
    let skipped = preview.excluded_entries.iter().map(|entry| entry.relative_path.as_str())
        .filter(|name| philon_radar_local::discovery::outside_project_scope(name))
        .collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>();
    if !skipped.is_empty() {
        let names = skipped.join(", ");
        scope.push_str(&format!(" (excluding {names})"));
        issues.push(DiagnosticIssue {
            code: "outside_project_scope".into(), level: DiagnosticLevel::Info,
            message: format!("Skipped top-level folders {names}. Open a folder separately to include its dependencies."),
            location: None, retryable: false,
        });
    }

    if opts.cancel.is_canceled(){
        report(ProgressStage::Canceled, 0, None, "Scan canceled");
        return Ok(canceled_envelope(request_id,scan_id,project_key,preview.root_display_name,opts.mode,started_at,Utc::now().to_rfc3339(),issues));
    }
    report(ProgressStage::Resolving, inventory.occurrences.len(), None, "Resolving dependency paths");
    if opts.cancel.is_canceled() {
        report(ProgressStage::Canceled, 0, None, "Scan canceled");
        return Ok(canceled_envelope(request_id,scan_id,project_key,preview.root_display_name,opts.mode,started_at,Utc::now().to_rfc3339(),issues));
    }
    if inventory.occurrences.is_empty() && issues.is_empty() {
        issues.push(DiagnosticIssue {
            code: "empty_inventory".into(), level: DiagnosticLevel::Warning,
            message: "No supported dependency inventory found. Select the folder containing your manifest and lockfile.".into(),
            location: None, retryable: false,
        });
    }
    if opts.check_installed {
        let _drift = observe_installed_npm(opts.root, &mut inventory.occurrences, &Utc::now().to_rfc3339());
    }

    let mut coverage_entries: Vec<QueryCoverageEntry> = Vec::new();
    let mut advisories_map: BTreeMap<String, Advisory> = BTreeMap::new();
    let mut findings: Vec<Finding> = Vec::new();
    let mut checked_count = 0u64;
    let mut failed_count = 0u64;
    let mut stale_count = 0u64;
    let mut excluded_count = 0u64;
    let mut not_requested_count = 0u64;
    let inventory_gaps = issues.iter().filter(|i| {
        i.level == DiagnosticLevel::Error && !i.code.ends_with("unsupported_version")
    }).count() as u64;
    let mut unresolved_count=inventory_gaps;
    let unsupported_versions = issues.iter().filter(|i| i.code.ends_with("unsupported_version")).count() as u64;
    let mut sources = Vec::new();
    let mut affected_occ_ids: BTreeSet<String> = BTreeSet::new();
    let mut affected_versions = BTreeSet::new();
    let mut affected_routes: BTreeSet<String> = BTreeSet::new();
    let mut unknown_routes: BTreeSet<String> = BTreeSet::new();
    let mut path_lower_bound = false;

    let (logical_routes, routes_lb) = inventory.count_logical_routes(10_000);
    if routes_lb {
        path_lower_bound = true;
    }

    let dest = if opts.destination.is_empty() {
        OSV_API_DESTINATION
    } else {
        opts.destination
    };

    if opts.mode == ScanMode::LocalOnly {
        for occ in &inventory.occurrences {
            if occ.relative_locator.is_empty() {
                continue;
            }
            not_requested_count += 1;
            coverage_entries.push(QueryCoverageEntry {
                query_key: format!(
                    "{}/{}@{}",
                    occ.ecosystem,
                    occ.canonical_name,
                    occ.version.exact_value().unwrap_or("unresolved")
                ),
                ecosystem: occ.ecosystem.clone(),
                package_name: occ.canonical_name.clone(),
                version: occ.version.exact_value().map(str::to_string),
                status: LookupCoverageStatus::NotRequested,
                reason: Some("Advisory data has not been checked (local-only mode).".to_string()),
                retryable: false,
                last_known_evidence: None,
            });
        }
        sources.push(SourceStatus {
            source_id: "local-only".to_string(),
            display_name: "Advisory lookup not requested".to_string(),
            revision: None,
            freshness: SourceFreshness::NotRequested,
            updated_at: None,
            is_sample: false,
            note: Some("Advisory data has not been checked.".to_string()),
        });
    } else {
        // Enforce backend consent allowlist strictly before ANY outbound lookup call.
        let local_policy = if index_path.is_some() {
            let preview=philon_radar_core::build_outbound_preview(dest,&inventory.occurrences,None).map_err(|e|EngineError::Lookup(e.to_string()))?;
            Some(ProjectConsentPolicy{project_key:project_key.clone(),destination:dest.into(),duration:philon_radar_core::ConsentDuration::OneTime,approved_keys:preview.candidate_public_keys.into_iter().collect(),revoked:false})
        }else{None};
        let decision = authorize_outbound_keys(dest, &inventory.occurrences, local_policy.as_ref().or(opts.consent_policy).filter(|p| p.project_key == project_key))
            .map_err(|e| EngineError::Lookup(e.to_string()))?;

        for ex in &decision.excluded_entries {
            excluded_count += 1;
            coverage_entries.push(QueryCoverageEntry {
                query_key: format!("{}/{}@{}", ex.ecosystem, ex.package_name, ex.version),
                ecosystem: ex.ecosystem.clone(),
                package_name: ex.package_name.clone(),
                version: if ex.version == "unresolved" {
                    None
                } else {
                    Some(ex.version.clone())
                },
                status: LookupCoverageStatus::Excluded,
                reason: Some(ex.reason.clone()),
                retryable: false,
                last_known_evidence: None,
            });
        }

        for blocked in &decision.blocked_unseen_keys {
            unresolved_count += 1;
            let (ecosystem, package) = blocked.split_once('/').unwrap_or(("npm", blocked));
            let (name, version) = package.rsplit_once('@').unwrap_or((package, "unresolved"));
            coverage_entries.push(QueryCoverageEntry {
                query_key: blocked.clone(),
                ecosystem: ecosystem.into(),
                package_name: name.into(),
                version: Some(version.into()),
                status: LookupCoverageStatus::Unresolved,
                reason: Some(if decision.revoked {
                    "Project outbound consent was revoked.".to_string()
                } else {
                    "Unseen public package requires explicit consent review before lookup."
                        .to_string()
                }),
                retryable: false,
                last_known_evidence: None,
            });
        }

        let local_index = if let Some(path) = index_path {
            report(ProgressStage::QueryingAdvisories, 0, None, "Opening the offline advisory index");
            Some(crate::offline::Index::open_read_only(path)
                .and_then(|mut db| db.load_for(Utc::now().timestamp(), &decision.authorized_keys, opts.cancel))
                .map_err(EngineError::Lookup)?)
        } else { None };
        let index = local_index.as_ref();
        if let Some(lookup) = index.map(|i|i as &dyn AdvisoryLookup).or(opts.lookup) {
            if !decision.authorized_keys.is_empty() {
                let total = decision.authorized_keys.len();
                let message = if index.is_some() { "Checking offline advisories" } else { "Checking approved advisory keys" };
                report(ProgressStage::QueryingAdvisories, 0, Some(total), message);
                let mut attempted = BTreeSet::new();
                let responses = if opts.cancel.is_canceled() { BTreeMap::new() }
                    else { lookup.query_keys(&decision.authorized_keys) };
                let mut hits: BTreeMap<(String, String, String), Vec<String>> = BTreeMap::new();
                for (i, key) in decision.authorized_keys.iter().enumerate() {
                    if opts.cancel.is_canceled() { break; }
                    if i > 0 && i % 20 == 0 { report(ProgressStage::QueryingAdvisories, i, Some(total), message); }
                    let formatted = key.formatted();
                    let mut entry = QueryCoverageEntry {
                        query_key: formatted.clone(),
                        ecosystem: key.ecosystem.clone(),
                        package_name: key.canonical_name.clone(),
                        version: Some(key.exact_version.clone()),
                        status: LookupCoverageStatus::Checked,
                        reason: None,
                        retryable: false,
                        last_known_evidence: lookup.last_known(&formatted),
                    };
                    let response = responses.get(&formatted);
                    let ids: &[String] = match response {
                        Some(LookupResult::Ok { advisory_ids }) => advisory_ids,
                        Some(LookupResult::Partial { reason, retryable, .. } | LookupResult::Failed { reason, retryable }) => {
                            entry.status = LookupCoverageStatus::Failed;
                            entry.reason = Some(reason.clone());
                            entry.retryable = *retryable;
                            match response {
                                Some(LookupResult::Partial { advisory_ids, .. }) => advisory_ids,
                                _ => &[],
                            }
                        }
                        Some(LookupResult::OutOfScope { reason }) => {
                            entry.status = LookupCoverageStatus::Excluded;
                            entry.reason = Some(reason.clone());
                            excluded_count += 1;
                            coverage_entries.push(entry);
                            continue;
                        }
                        None => {
                            entry.status = LookupCoverageStatus::Failed;
                            entry.reason = Some("Missing advisory transport response.".into());
                            entry.retryable = true;
                            &[]
                        }
                    };
                    let mut active = Vec::new();
                    for id in ids {
                        if opts.cancel.is_canceled() { break; }
                        if attempted.insert(id.clone()) {
                            if let Ok(adv) = lookup.fetch_advisory(id) {
                                advisories_map.insert(id.clone(), adv);
                            }
                        }
                        match advisories_map.get(id) {
                            Some(adv) if adv.withdrawn.is_some() => continue,
                            None => {
                                entry.status = LookupCoverageStatus::Failed;
                                entry.reason = Some("Advisory details are unavailable. Match pending review.".into());
                                entry.retryable = true;
                            }
                            _ => {}
                        }
                        active.push(id);
                    }
                    let failed = entry.status == LookupCoverageStatus::Failed;
                    if failed && index.and_then(|i| i.sources.get(&key.ecosystem))
                        .is_some_and(|s| s.freshness == SourceFreshness::Stale) {
                        entry.status = LookupCoverageStatus::Stale;
                        stale_count += 1;
                    }
                    if failed { failed_count += 1; } else { checked_count += 1; }
                    coverage_entries.push(entry);
                    if active.is_empty() && !failed { continue; }
                    for occ in &inventory.occurrences {
                        if occ.source_classification != SourceClassification::PublicRegistry
                            || occ.ecosystem != key.ecosystem
                            || occ.canonical_name != key.canonical_name
                            || occ.version.exact_value() != Some(key.exact_version.as_str())
                        { continue; }
                        for id in &active {
                            hits.entry((key.ecosystem.clone(), key.canonical_name.clone(), (*id).clone()))
                                .or_default().push(occ.id.clone());
                        }
                        if failed {
                            let (paths, truncated) = inventory.paths_to_occurrence(&occ.id, DEFAULT_MAX_PATHS_PER_TARGET);
                            path_lower_bound |= truncated;
                            unknown_routes.extend(paths.into_iter().map(|p| p.route_id));
                        }
                    }
                }

                if !opts.cancel.is_canceled() {
                    report(ProgressStage::QueryingAdvisories, total, Some(total), message);
                }
                for ((ecosystem, pkg, adv_id), mut occ_ids) in hits {
                    if opts.cancel.is_canceled() { break; }
                    occ_ids.sort();
                    occ_ids.dedup();
                    let mut paths = Vec::new();
                    let mut versions = BTreeSet::new();
                    let adv = advisories_map.get(&adv_id);
                    let mut observations = Vec::new();
                    for oid in &occ_ids {
                        if adv.is_some() { affected_occ_ids.insert(oid.clone()); }
                        if let Some(occ) = inventory.occurrence_by_id(oid) {
                            observations.push(occ.observation.as_ref().and_then(|o| o.status));
                            if let Some(v) = occ.version.exact_value() {
                                versions.insert(v.to_string());
                                if adv.is_some() { affected_versions.insert((ecosystem.clone(), pkg.clone(), v.to_string())); }
                            }
                        }
                        let (mut p, trunc) =
                            inventory.paths_to_occurrence(oid, DEFAULT_MAX_PATHS_PER_TARGET);
                        if trunc {
                            path_lower_bound = true;
                        }
                        if adv.is_some() {
                            affected_routes.extend(p.iter().map(|route|route.route_id.clone()));
                        }
                        paths.append(&mut p);
                    }
                    let local_installation_state = if observations.contains(&Some(LocalObservationStatus::Different)) {
                        LocalInstallationState::DriftDetected
                    } else if observations.iter().all(|s| *s == Some(LocalObservationStatus::Matched)) {
                        LocalInstallationState::MatchesLockfile
                    } else if observations.iter().all(|s| *s == Some(LocalObservationStatus::NotFoundInScope)) {
                        LocalInstallationState::Missing
                    } else if observations.iter().all(|s| s.is_none() || *s == Some(LocalObservationStatus::Unchecked)) {
                        LocalInstallationState::NotChecked
                    } else {
                        LocalInstallationState::Unknown
                    };
                    let (affected_paths, unknown_paths) = if adv.is_some() { (paths, vec![]) } else { (vec![], paths) };
                    findings.push(Finding {
                        id: stable_id("fnd", &[&project_key, &ecosystem, &pkg, &adv_id]),
                        project_key: project_key.clone(),
                        ecosystem,
                        canonical_package: pkg,
                        advisory_id: adv_id,
                        aliases: adv.map(|a| a.aliases.clone()).unwrap_or_default(),
                        affected_versions: versions.into_iter().collect(),
                        affected_occurrence_ids: occ_ids,
                        affected_paths,
                        unknown_paths,
                        path_count_is_lower_bound: path_lower_bound,
                        evidence_state: if adv.is_some(){EvidenceState::Affected}else{EvidenceState::Unverified},
                        severity: adv
                            .and_then(|a| a.severities.first().cloned())
                            .unwrap_or(SeverityValue::Unavailable {
                                reason: "Upstream severity unavailable.".to_string(),
                            }),
                        patch_candidates: vec![],
                        unknowns: vec![],
                        review_status: ReviewStatus::Open,
                        local_installation_state,
                    });
                }
            }
            if let Some(index) = local_index {
                sources.extend(index.sources.into_values());
            } else {
                let status = lookup.source_status();
                if status.freshness == SourceFreshness::Stale { stale_count = failed_count; }
                sources.push(status);
            }
        } else {
            // Live OSV client is wired in step 13; never fall back to demo fixtures.
            sources.push(SourceStatus {
                source_id: "osv-unavailable".to_string(),
                display_name: if decision.blocked_unseen_keys.is_empty() { "OSV lookup unavailable" } else { "OSV approval required" }.into(),
                revision: None,
                freshness: SourceFreshness::Unavailable,
                updated_at: None,
                is_sample: false,
                note: Some("No live lookup was made. Review OSV approval for this project.".into()),
            });
            for key in &decision.authorized_keys {
                failed_count += 1;
                coverage_entries.push(QueryCoverageEntry {
                    query_key: key.formatted(),
                    ecosystem: key.ecosystem.clone(),
                    package_name: key.canonical_name.clone(),
                    version: Some(key.exact_version.clone()),
                    status: LookupCoverageStatus::Failed,
                    reason: Some("Live advisory lookup client is not configured in this build.".to_string()),
                    retryable: true,
                    last_known_evidence: None,
                });
            }
        }
    }

    if opts.cancel.is_canceled(){
        report(ProgressStage::Canceled, 0, None, "Scan canceled");
        return Ok(canceled_envelope(request_id,scan_id,project_key,preview.root_display_name,opts.mode,started_at,Utc::now().to_rfc3339(),issues));
    }
    report(ProgressStage::Analyzing, inventory.edges.len(), None, "Summarizing dependency relationships");
    coverage_entries.sort_by(|a, b| a.query_key.cmp(&b.query_key));

    let complete = !inventory.occurrences.is_empty() && failed_count == 0 && unresolved_count == 0 && unsupported_versions == 0
        && (opts.mode == ScanMode::LocalOnly || checked_count > 0);
    let status = if complete {
        EnvelopeStatus::Completed
    } else {
        EnvelopeStatus::Incomplete
    };

    let advisory_groups = if opts.mode == ScanMode::LocalOnly || !complete {
        None
    } else {
        Some(findings.len() as u64)
    };
    let distinct_affected_versions = if opts.mode == ScanMode::LocalOnly || !complete {
        None
    } else {
        Some(affected_versions.len() as u64)
    };

    let portable_project_name = if !inventory.project_name.is_empty()
        && inventory.project_name != "unknown"
        && inventory.project_name != "workspace"
    {
        inventory.project_name.clone()
    } else {
        "project".to_string()
    };

    let ended_at = Utc::now().to_rfc3339();
    let mut envelope = ProtocolEnvelope {
        schema_version: PROTOCOL_SCHEMA_VERSION.to_string(),
        request_id: request_id.clone(),
        scan_id: scan_id.clone(),
        status,
        coverage: CoverageSummary {
            scope_description: scope.to_string(),
            denominator: checked_count + failed_count + (unresolved_count - inventory_gaps),
            checked_count,
            failed_count,
            unresolved_count,
            unsupported_count: preview.unsupported_files.len() as u64 + unsupported_versions,
            excluded_count,
            stale_count,
            not_requested_count,
            complete,
            entries: coverage_entries,
            sources,
        },
        payload: ScanReport {
            scan: ScanMetadata {
                project_key: project_key.clone(),
                project_name: portable_project_name.clone(),
                scope_description: scope.to_string(),
                lockfile_hashes,
                parser_version: inventory.parser_version,
                started_at,
                ended_at,
                mode: opts.mode,
                is_sample: false,
                canceled: false,
            },
            counts: ScanCounts {
                advisory_groups,
                distinct_affected_versions,
                physical_occurrences: inventory.occurrences.len() as u64,
                logical_routes,
                affected_occurrences: affected_occ_ids.len() as u64,
                affected_routes: affected_routes.len() as u64,
                unknown_routes: unknown_routes.len() as u64,
                path_count_is_lower_bound: path_lower_bound,
            },
            occurrences: inventory.occurrences,
            edges: inventory.edges,
            advisories: advisories_map.into_values().collect(),
            findings,
        },
        issues,
    };

    envelope.payload.derive_patch_candidates();
    if opts.storage.is_some() && !opts.cancel.is_canceled() {
        report(ProgressStage::Persisting, 0, None, "Saving the local snapshot");
    }
    if opts.cancel.is_canceled() {
        report(ProgressStage::Canceled, 0, None, "Scan canceled");
        return Ok(canceled_envelope(request_id, scan_id, project_key, preview.root_display_name, opts.mode, envelope.payload.scan.started_at, Utc::now().to_rfc3339(), envelope.issues));
    }
    if let Some(store) = opts.storage {
        let root_str = match github {
            Some(repo)=>repo.url(),
            None=>fs::canonicalize(opts.root).map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        };
        store.upsert_project(&project_key, &preview.root_display_name, &root_str).map_err(|_|EngineError::Lookup("Cannot save project.".into()))?;
        store.save_scan_snapshot(&envelope).map_err(|_|EngineError::Lookup("Cannot save scan history.".into()))?;
    }

    report(ProgressStage::Completed, envelope.payload.occurrences.len(), None,
        if complete { "Scan finished" } else { "Scan finished with partial coverage" });
    Ok(envelope)
}

/// Compares two persisted snapshots from SQLite without modifying historical records.
pub fn compare_persisted_snapshots(
    store: &Storage,
    baseline_scan_id: &str,
    target_scan_id: &str,
    baseline_label: &str,
    target_label: &str,
) -> Result<philon_radar_core::ComparisonReport, EngineError> {
    let base = store
        .get_scan(baseline_scan_id)
        .map_err(|e| EngineError::Lookup(e.to_string()))?
        .ok_or_else(|| EngineError::Lookup(format!("Baseline scan '{baseline_scan_id}' not found.")))?;
    let target = store
        .get_scan(target_scan_id)
        .map_err(|e| EngineError::Lookup(e.to_string()))?
        .ok_or_else(|| EngineError::Lookup(format!("Target scan '{target_scan_id}' not found.")))?;
    Ok(philon_radar_core::compare_scans(
        &base.scan_id,
        &base.payload,
        &base.coverage,
        &target.scan_id,
        &target.payload,
        &target.coverage,
        baseline_label,
        target_label,
    ))
}

#[allow(clippy::too_many_arguments)]
fn canceled_envelope(
    request_id: String,
    scan_id: String,
    project_key: String,
    project_name: String,
    mode: ScanMode,
    started_at: String,
    ended_at: String,
    issues: Vec<DiagnosticIssue>,
) -> ProtocolEnvelope<ScanReport> {
    ProtocolEnvelope {
        schema_version: PROTOCOL_SCHEMA_VERSION.to_string(),
        request_id,
        scan_id,
        status: EnvelopeStatus::Canceled,
        coverage: CoverageSummary {
            scope_description: "npm".to_string(),
            denominator: 0,
            checked_count: 0,
            failed_count: 0,
            unresolved_count: 0,
            unsupported_count: 0,
            excluded_count: 0,
            stale_count: 0,
            not_requested_count: 0,
            complete: false,
            entries: vec![],
            sources: vec![],
        },
        payload: ScanReport {
            scan: ScanMetadata {
                project_key,
                project_name,
                scope_description: "npm".to_string(),
                lockfile_hashes: BTreeMap::new(),
                parser_version: "canceled".to_string(),
                started_at,
                ended_at,
                mode,
                is_sample: false,
                canceled: true,
            },
            counts: ScanCounts {
                advisory_groups: None,
                distinct_affected_versions: None,
                physical_occurrences: 0,
                logical_routes: 0,
                affected_occurrences: 0,
                affected_routes: 0,
                unknown_routes: 0,
                path_count_is_lower_bound: false,
            },
            occurrences: vec![],
            edges: vec![],
            advisories: vec![],
            findings: vec![],
        },
        issues,
    }
}
