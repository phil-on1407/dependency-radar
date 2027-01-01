mod ci;
mod editor_ai;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;

use clap::{Parser, Subcommand, ValueEnum};
use philon_radar_core::{
    app_info, build_portable_report, build_upgrade_plan, render_markdown_report,
    write_report_atomically, ComparisonOutcome, DemoCaseId, EnvelopeStatus, EvidenceState,
    ProtocolEnvelope, ReportExportOptions, ReportFormat, ScanMode, ScanReport,
    APPROVED_ADVISORY_DESTINATIONS, OSV_API_DESTINATION,
};
use philon_radar_engine::{
    compare_persisted_snapshots, explain_package_paths, load_external_consent_file,
    project_key_for_root, reject_normal_scan_fixture_fallback, run_demo_compare, run_demo_scan,
    run_repository_scan, OfflineDatasetLookup, RepositoryScanOptions,
};
use philon_radar_local::{discover_repository, CancellationFlag, DiscoveryLimits};
use philon_radar_storage::Storage;

const EXIT_OK: u8 = 0;
const EXIT_ERROR: u8 = 1;
const EXIT_INCOMPLETE: u8 = 3;
const EXIT_CANCELED: u8 = 130;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum OutputFormat {
    Json,
    Human,
}

#[derive(Debug, Parser)]
#[command(
    name = "philon-radar",
    about = "Local-first dependency scanner CLI (Dependency Radar).",
    disable_version_flag = true
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    #[command(hide=true)]
    EditorExplain,
    /// Produce local SARIF 2.1.0 with optional owner policy and baseline.
    Ci { #[arg(long)] input:PathBuf, #[arg(long)] policy:Option<PathBuf>, #[arg(long)] baseline:Option<PathBuf> },
    /// Opt into local JavaScript and TypeScript syntax review.
    Usage { #[arg(long)] path:PathBuf, #[arg(long)] package:String },
    /// Export CycloneDX 1.6 JSON or compare a 1.6 or 1.7 build inventory locally.
    Sbom { #[arg(long)] input:PathBuf, #[arg(long)] artifact:String, #[arg(long)] build:Option<PathBuf> },
    /// Preview, import, inspect (status) or clear a private offline index.
    Index { operation:String, #[arg(long)] db:PathBuf, #[arg(long)] input:Option<PathBuf>, #[arg(long)] sha256:Option<String> },
    /// Read a selected NuGet project.assets.json file without private restore paths.
    Assets { #[arg(long)] input: PathBuf },
    /// Print application version, brand identity, and protocol version.
    Version {
        /// Emit version metadata as JSON on stdout.
        #[arg(long)]
        json: bool,
    },
    /// Discover approved dependency files inside a local repository (read-only).
    Discover {
        /// Path to a repository root.
        #[arg(long)]
        path: PathBuf,
        /// Output format (json or human).
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Run deterministic offline fixture scenarios (A, B, C, D).
    Demo {
        #[command(subcommand)]
        action: DemoCommands,
    },
    /// Print a disabled one-time OSV policy containing public keys only. Review it before enabling.
    ConsentPreview { #[arg(long)] path:PathBuf },
    /// Scan a local repository (local-only by default; fixture fallback is forbidden).
    Scan {
        /// Path to a repository root.
        #[arg(long)]
        path: PathBuf,
        /// Scan privacy mode (local-only or online).
        #[arg(long, default_value = "local-only")]
        mode: String,
        /// Force new online lookups even with a warm history database.
        #[arg(long)]
        refresh: bool,
        /// External consent policy JSON file outside the scanned repository, or - for one-time stdin.
        #[arg(long)]
        consent_file: Option<PathBuf>,
        /// Previously reviewed private index database for offline-index mode.
        #[arg(long)]
        index: Option<PathBuf>,
        /// Optional deterministic offline advisory dataset JSON file (distinct from demo fixtures).
        #[arg(long)]
        advisory_dataset: Option<PathBuf>,
        /// Opt-in check for installed node_modules package metadata.
        #[arg(long)]
        check_installed: bool,
        /// Optional SQLite database path for persisting scan history.
        #[arg(long)]
        db: Option<PathBuf>,
        /// Output format (json or human).
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
        /// Rejected flag proving normal scans never fall back to demo fixtures.
        #[arg(long)]
        fixture: bool,
    },
    /// List persisted projects stored in the local SQLite database.
    Projects {
        /// Path to the local SQLite database.
        #[arg(long)]
        db: PathBuf,
        /// Output format (json or human).
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Explain every physical copy and logical root-to-package route for a package.
    Explain {
        /// Path to a repository root.
        #[arg(long)]
        path: PathBuf,
        /// Package name to trace.
        #[arg(long)]
        package: String,
        /// Output format (json or human).
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Show configured advisory sources, allowlist destinations, and cache status.
    Sources {
        /// Optional path to the local SQLite database.
        #[arg(long)]
        db: Option<PathBuf>,
        /// Output format (json or human).
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Generate a read-only upgrade plan grouped by direct parent without modifying the target.
    Plan {
        /// Path to a repository root.
        #[arg(long)]
        path: PathBuf,
        /// Scan privacy mode (local-only or online).
        #[arg(long, default_value = "local-only")]
        mode: String,
        /// External consent policy JSON file (must reside outside the scanned repository).
        #[arg(long)]
        consent_file: Option<PathBuf>,
        /// Optional deterministic offline advisory dataset JSON file.
        #[arg(long)]
        advisory_dataset: Option<PathBuf>,
        /// Output format (json or human).
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Compare two persisted scan snapshots from SQLite (never mutates history).
    Compare {
        /// Baseline scan ID.
        #[arg(long)]
        from: String,
        /// Target scan ID.
        #[arg(long)]
        to: String,
        /// Path to the local SQLite database.
        #[arg(long)]
        db: PathBuf,
        /// Output format (json or human).
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Export a default-redacted portable JSON or Markdown report from a scan JSON file.
    Export {
        /// Input scan envelope JSON file.
        #[arg(long)]
        input: PathBuf,
        /// Output report file path (must be outside --scanned-root if provided).
        #[arg(long)]
        output: PathBuf,
        /// Optional scanned repository root to guard against writing inside the target.
        #[arg(long)]
        scanned_root: Option<PathBuf>,
        /// Export format (json or markdown).
        #[arg(long, visible_alias = "format", default_value = "markdown")]
        report_format: String,
        /// Allow overwriting an existing export file.
        #[arg(long)]
        overwrite: bool,
        /// Opt in to including relative repository file paths.
        #[arg(long)]
        include_relative_paths: bool,
    },
}

#[derive(Debug, Subcommand)]
enum DemoCommands {
    /// Scan one of the four synthetic offline demo cases (A, B, C, or D).
    Scan {
        /// Demo case identifier (A, B, C, or D).
        #[arg(long)]
        case: String,
        /// Output format (json or human).
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
        /// Optional path to examples/scan-cases directory.
        #[arg(long)]
        fixtures_dir: Option<PathBuf>,
        /// Optional single lookup key to retry (e.g. npm/lodash@4.17.21).
        #[arg(long)]
        retry: Option<String>,
    },
    /// Compare two synthetic offline demo cases (for example A to B, B to C, B to D).
    Compare {
        /// Baseline demo case identifier (A, B, C, or D).
        #[arg(long)]
        from: String,
        /// Target demo case identifier (A, B, C, or D).
        #[arg(long)]
        to: String,
        /// Output format (json or human).
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
        /// Optional path to examples/scan-cases directory.
        #[arg(long)]
        fixtures_dir: Option<PathBuf>,
    },
}

fn resolve_fixtures_dir(explicit: Option<PathBuf>) -> Result<PathBuf, String> {
    if let Some(dir) = explicit {
        if dir.is_dir() {
            return Ok(dir);
        }
        return Err(format!(
            "Fixtures directory does not exist: {}",
            dir.display()
        ));
    }
    if let Ok(env_dir) = std::env::var("PHILON_RADAR_FIXTURES_DIR") {
        let dir = PathBuf::from(env_dir);
        if dir.is_dir() {
            return Ok(dir);
        }
    }
    Ok(PathBuf::new())
}

fn read_scan(path:&std::path::Path)->Result<ProtocolEnvelope<ScanReport>,String>{
    philon_radar_core::parse_protocol_envelope(&read_input(path)?).map_err(|_|"Invalid scan envelope or unsupported protocol.".into())
}
fn read_input(path: &std::path::Path) -> Result<String,String> {
    use std::io::Read;
    let file=std::fs::File::open(path).map_err(|_|"Cannot open input file.")?;
    if !file.metadata().map_err(|_|"Cannot inspect input.")?.is_file(){return Err("Expected a regular file.".into())}
    let mut text=String::new();
    file.take(16*1024*1024+1).read_to_string(&mut text).map_err(|_|"Invalid UTF-8 input.")?;
    if text.len()>16*1024*1024{return Err("Input exceeds 16 MiB.".into())}
    Ok(text)
}

fn write_json<T: serde::Serialize>(value: &T) -> Result<(), String> {
    let encoded = serde_json::to_string_pretty(value)
        .map_err(|err| format!("Failed to serialize JSON output: {err}"))?;
    let mut out = io::stdout().lock();
    writeln!(out, "{encoded}").map_err(|err| format!("Failed to write stdout: {err}"))
}

fn outcome_label(outcome: ComparisonOutcome) -> &'static str {
    match outcome {
        ComparisonOutcome::Remaining => "remaining",
        ComparisonOutcome::ResolvedInLockfile => "resolved_in_lockfile",
        ComparisonOutcome::Unverified => "unverified",
        ComparisonOutcome::Introduced => "introduced",
        ComparisonOutcome::Withdrawn => "withdrawn",
        ComparisonOutcome::ScopeChanged => "scope_changed",
        ComparisonOutcome::NoApplicableFindings => "no_applicable_findings",
        ComparisonOutcome::Unknown => "unknown",
    }
}

fn run(cli: Cli) -> Result<u8, String> {
    match cli.command {
        Commands::EditorExplain=>editor_ai::run(),
        Commands::Ci{input,policy,baseline}=>{
            let env=read_scan(&input)?;
            if env.status==EnvelopeStatus::Canceled || env.payload.scan.canceled{return Ok(EXIT_CANCELED)}
            let rules=policy.map(|path|serde_json::from_str::<ci::Policy>(&read_input(&path)?).map_err(|_|"Invalid owner policy.".to_string())).transpose()?;
            let previous=baseline.as_deref().map(read_scan).transpose()?;
            let (sarif,code)=ci::evaluate(&env,previous.as_ref(),rules)?;
            write_json(&sarif)?; Ok(code)
        }
        Commands::Usage{path,package}=>{
            let review=philon_radar_local::usage::review(&path,&package,true)?;
            write_json(&review)?;
            Ok(if review.skipped>0{EXIT_INCOMPLETE}else{EXIT_OK})
        }
        Commands::Sbom{input,artifact,build}=>{
            let env=read_scan(&input)?;
            let result=match build {
                Some(path)=>philon_radar_core::sbom::compare(&env.payload,&artifact,&serde_json::from_str(&read_input(&path)?).map_err(|_|"Invalid build JSON.")?),
                None=>philon_radar_core::sbom::export(&env.payload,&artifact),
            }?;
            write_json(&result)?; Ok(EXIT_OK)
        }
        Commands::Index {operation,db,input,sha256}=>{
            write_json(&philon_radar_engine::index_action(&db,&operation,input.as_deref(),sha256.as_deref())?)?;
            Ok(EXIT_OK)
        }
        Commands::Assets { input } => {
            write_json(&philon_radar_engine::assets(&read_input(&input)?)?)?;
            Ok(EXIT_OK)
        }
        Commands::Version { json } => {
            let info = app_info();
            if json {
                write_json(&info)?;
            } else {
                let mut out = io::stdout().lock();
                writeln!(
                    out,
                    "{} ({}) v{} — protocol v{} (major {})",
                    info.brand.display_name,
                    info.brand.namespace,
                    info.version,
                    info.protocol_schema_version,
                    info.protocol_major
                )
                .map_err(|err| format!("Failed to write stdout: {err}"))?;
            }
            Ok(EXIT_OK)
        }
        Commands::Discover { path, format } => {
            let preview = discover_repository(
                &path,
                DiscoveryLimits::default(),
                &CancellationFlag::new(),
            )
            .map_err(|e| e.to_string())?;
            match format {
                OutputFormat::Json => write_json(&preview)?,
                OutputFormat::Human => {
                    let mut out = io::stdout().lock();
                    writeln!(
                        out,
                        "Discovery preview for '{}' (local-only, read-only)",
                        preview.root_display_name
                    )
                    .map_err(|e| e.to_string())?;
                    writeln!(
                        out,
                        "Supported: {} | Unsupported: {} | Excluded: {} | Unavailable: {} | Canceled: {}",
                        preview.supported_files.len(),
                        preview.unsupported_files.len(),
                        preview.excluded_entries.len(),
                        preview.unavailable_entries.len(),
                        preview.canceled
                    )
                    .map_err(|e| e.to_string())?;
                    for f in &preview.supported_files {
                        writeln!(out, "  [supported]   {}", f.relative_path)
                            .map_err(|e| e.to_string())?;
                    }
                    for f in &preview.unsupported_files {
                        writeln!(out, "  [unsupported] {}", f.relative_path)
                            .map_err(|e| e.to_string())?;
                    }
                    for f in &preview.unavailable_entries {
                        writeln!(
                            out,
                            "  [unavailable] {} ({})",
                            f.relative_path,
                            f.reason.as_deref().unwrap_or("unavailable")
                        )
                        .map_err(|e| e.to_string())?;
                    }
                }
            }
            if preview.canceled {
                Ok(EXIT_CANCELED)
            } else {
                Ok(EXIT_OK)
            }
        }
        Commands::ConsentPreview{path}=>{
            let prepared=philon_radar_engine::scan::PreparedProject::read(&path,None,&CancellationFlag::new(),|_,_,_,_|{}).map_err(|e|e.to_string())?;
            let keys=prepared.outbound().map_err(|e|e.to_string())?.candidate_public_keys;
            write_json(&serde_json::json!({"projectKey":prepared.key,"destination":OSV_API_DESTINATION,"approvedKeys":keys,"revoked":true}))?;
            Ok(EXIT_OK)
        }
        Commands::Scan {
            path,index,refresh,
            mode,
            consent_file,
            advisory_dataset,
            check_installed,
            db,
            format,
            fixture,
        } => {
            reject_normal_scan_fixture_fallback(fixture).map_err(|e| e.to_string())?;
            let scan_mode = match mode.as_str() {
                "local-only" | "local" => ScanMode::LocalOnly,
                "online" => ScanMode::AuthorizedOnline,
                "offline-index" => ScanMode::OfflineIndex,
                other => return Err(format!("Invalid scan mode '{other}'. Expected local-only, offline-index, or online.")),
            };
            let target=std::fs::canonicalize(&path).map_err(|_|"Project root is not accessible.")?;
            for file in db.iter().chain(index.iter()) {
                let resolved=if file.exists(){std::fs::canonicalize(file)}else{
                    let parent=file.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
                    std::fs::canonicalize(parent)
                }.map_err(|_|"Choose an existing directory outside the target.")?;
                if resolved.starts_with(&target)||file.is_symlink(){return Err("Keep scan history and indexes outside the scanned target.".into())}
            }
            let project_key = project_key_for_root(&path).map_err(|e| e.to_string())?;
            let online=scan_mode==ScanMode::AuthorizedOnline;
            if online && (index.is_some() || advisory_dataset.is_some()) {
                return Err("Use offline-index for supplied feeds or recorded responses.".into());
            }
            if refresh && !online {return Err("--refresh requires online mode.".into());}
            let stdin=std::path::Path::new("-");
            let consent_policy = match consent_file.as_deref() {
                Some(cf) if cf==stdin=>{
                    use std::io::Read;
                    let mut raw=String::new();
                    io::stdin().take(4*1024*1024+1).read_to_string(&mut raw).map_err(|_|"Cannot read consent.")?;
                    if raw.len()>4*1024*1024{return Err("Consent exceeds 4 MiB.".into());}
                    Some(philon_radar_engine::dataset::parse_consent(&raw,&project_key).map_err(|e|e.to_string())?)
                }
                Some(cf) => Some(
                    load_external_consent_file(&path, cf, &project_key)
                        .map_err(|e| e.to_string())?,
                ),
                None => None,
            };
            let dataset = match advisory_dataset {
                Some(ds) => Some(OfflineDatasetLookup::load(&ds).map_err(|e| e.to_string())?),
                None => None,
            };
            let cancel = CancellationFlag::new();
            let live=if online {
                if consent_policy.as_ref().is_some_and(|p|p.destination!=OSV_API_DESTINATION){
                    return Err("Online scans only allow the OSV API.".into());
                }
                consent_policy.as_ref().map(|policy|philon_radar_engine::live::Live::external(
                    &path,consent_file.as_deref().filter(|p|*p!=stdin),db.as_deref(),policy,&cancel,refresh))
            } else {None};
            let lookup_ref = dataset.as_ref().map(|d| d as &dyn philon_radar_core::AdvisoryLookup)
                .or_else(||live.as_ref().map(|l|l as &dyn philon_radar_core::AdvisoryLookup));
            let mut storage = match db.as_ref() {
                Some(db_path) => Some(Storage::open(db_path).map_err(|e| e.to_string())?),
                None => None,
            };
            let options = RepositoryScanOptions {
                root: &path,
                mode: scan_mode,
                check_installed,
                destination: consent_policy
                    .as_ref()
                    .map(|p| p.destination.as_str())
                    .unwrap_or(OSV_API_DESTINATION),
                consent_policy: consent_policy.as_ref(),
                lookup: lookup_ref,
                storage: storage.as_mut(),
                cancel: &cancel,
            };
            let envelope=match index.as_deref(){
                Some(db)=>philon_radar_engine::scan::scan_with_index(options,db),
                None=>run_repository_scan(options),
            }.map_err(|e|e.to_string())?;

            match format {
                OutputFormat::Json => write_json(&envelope)?,
                OutputFormat::Human => {
                    let mut out = io::stdout().lock();
                    writeln!(
                        out,
                        "Scan for '{}' (mode={:?}, status={:?})",
                        envelope.payload.scan.project_name, envelope.payload.scan.mode, envelope.status
                    )
                    .map_err(|e| e.to_string())?;
                    writeln!(
                        out,
                        "Physical occurrences: {} | Logical routes: {} | Not requested: {} | Checked: {} | Failed: {}",
                        envelope.payload.counts.physical_occurrences,
                        envelope.payload.counts.logical_routes,
                        envelope.coverage.not_requested_count,
                        envelope.coverage.checked_count,
                        envelope.coverage.failed_count
                    )
                    .map_err(|e| e.to_string())?;
                    if index.is_some() {
                        for source in &envelope.coverage.sources {
                            writeln!(out, "{} · {:?}", source.display_name, source.freshness)
                                .map_err(|e| e.to_string())?;
                        }
                    }
                    for issue in &envelope.issues {
                        writeln!(out, "{}: {}", issue.code, issue.message).map_err(|e| e.to_string())?;
                    }
                    if envelope.payload.scan.mode == ScanMode::LocalOnly {
                        writeln!(out, "Advisory data has not been checked.").map_err(|e| e.to_string())?;
                    }
                }
            }

            if envelope.status == EnvelopeStatus::Canceled {
                Ok(EXIT_CANCELED)
            } else if envelope.status == EnvelopeStatus::Incomplete {
                let _ = writeln!(io::stderr(), "Incomplete coverage. Review scan issues and advisory lookup status.");
                Ok(EXIT_INCOMPLETE)
            } else {
                Ok(EXIT_OK)
            }
        }
        Commands::Projects { db, format } => {
            let store = Storage::open(&db).map_err(|e| e.to_string())?;
            let projects = store.list_projects().map_err(|e| e.to_string())?;
            match format {
                OutputFormat::Json => write_json(&projects)?,
                OutputFormat::Human => {
                    let mut out = io::stdout().lock();
                    if projects.is_empty() {
                        writeln!(out, "No saved projects.").map_err(|e| e.to_string())?;
                    }
                    for p in &projects {
                        writeln!(out, "{} — {} (updated {})", p.project_key, p.display_name, p.updated_at)
                            .map_err(|e| e.to_string())?;
                    }
                }
            }
            Ok(EXIT_OK)
        }
        Commands::Explain {
            path,
            package,
            format,
        } => {
            let report = explain_package_paths(&path, &package).map_err(|e| e.to_string())?;
            match format {
                OutputFormat::Json => write_json(&report)?,
                OutputFormat::Human => {
                    let mut out = io::stdout().lock();
                    writeln!(
                        out,
                        "Explain '{}' in '{}' ({} physical copies, {} logical routes)",
                        report.query_package,
                        report.project_name,
                        report.physical_copies,
                        report.logical_routes
                    )
                    .map_err(|e| e.to_string())?;
                    for occ in &report.occurrences {
                        writeln!(out, "  {}@{} ({})", occ.canonical_name, occ.version, occ.relative_locator)
                            .map_err(|e| e.to_string())?;
                        for p in &occ.paths {
                            writeln!(out, "    [{:?}] {}", p.effective_scope, p.steps.join(" -> "))
                                .map_err(|e| e.to_string())?;
                        }
                    }
                }
            }
            Ok(EXIT_OK)
        }
        Commands::Sources { db, format } => {
            let cached_entries: i64 = match db {
                Some(db_path) => {
                    let store = Storage::open(&db_path).map_err(|e| e.to_string())?;
                    store
                        .raw_connection()
                        .query_row("SELECT COUNT(*) FROM advisory_cache", [], |r| r.get(0))
                        .unwrap_or(0)
                }
                None => 0,
            };
            let summary = serde_json::json!({
                "defaultMode": "local_only",
                "approvedDestinations": APPROVED_ADVISORY_DESTINATIONS,
                "cachedEntries": cached_entries,
            });
            match format {
                OutputFormat::Json => write_json(&summary)?,
                OutputFormat::Human => {
                    let mut out = io::stdout().lock();
                    writeln!(out, "Default mode: local_only").map_err(|e| e.to_string())?;
                    writeln!(out, "Cached entries: {cached_entries}").map_err(|e| e.to_string())?;
                    for dest in APPROVED_ADVISORY_DESTINATIONS {
                        writeln!(out, "  allowlisted: {dest}").map_err(|e| e.to_string())?;
                    }
                }
            }
            Ok(EXIT_OK)
        }
        Commands::Demo { action } => match action {
            DemoCommands::Scan {
                case,
                format,
                fixtures_dir,
                retry,
            } => {
                let case_id = DemoCaseId::from_str(&case).map_err(|e| e.to_string())?;
                let dir = resolve_fixtures_dir(fixtures_dir)?;
                let envelope =
                    run_demo_scan(&dir, case_id, retry.as_deref()).map_err(|e| e.to_string())?;

                match format {
                    OutputFormat::Json => write_json(&envelope)?,
                    OutputFormat::Human => {
                        let mut out = io::stdout().lock();
                        writeln!(
                            out,
                            "SAMPLE · Synthetic offline fixture (not live vulnerability data)"
                        )
                        .map_err(|e| e.to_string())?;
                        writeln!(
                            out,
                            "Case {} ({}): status={:?}, complete={}, checked={}, failed={}",
                            case_id.as_str(),
                            envelope.payload.scan.project_name,
                            envelope.status,
                            envelope.coverage.complete,
                            envelope.coverage.checked_count,
                            envelope.coverage.failed_count
                        )
                        .map_err(|e| e.to_string())?;
                        let issues_display = envelope
                            .payload
                            .counts
                            .advisory_groups
                            .map(|n| n.to_string())
                            .unwrap_or_else(|| "unknown (incomplete)".to_string());
                        writeln!(
                            out,
                            "Advisory groups: {issues_display} | Physical copies: {} | Affected routes: {} | Unknown routes: {}",
                            envelope.payload.counts.physical_occurrences,
                            envelope.payload.counts.affected_routes,
                            envelope.payload.counts.unknown_routes
                        )
                        .map_err(|e| e.to_string())?;
                        for finding in &envelope.payload.findings {
                            let label = match finding.evidence_state {
                                EvidenceState::Affected => "affected",
                                EvidenceState::Unverified => "unverified",
                                EvidenceState::CleanVerified => "clean",
                                _ => "other",
                            };
                            writeln!(
                                out,
                                "  - [{}] {}/{} ({})",
                                label,
                                finding.ecosystem,
                                finding.canonical_package,
                                finding.advisory_id
                            )
                            .map_err(|e| e.to_string())?;
                            for p in &finding.affected_paths {
                                writeln!(out, "      affected route: {}", p.steps.join(" -> "))
                                    .map_err(|e| e.to_string())?;
                            }
                            for p in &finding.unknown_paths {
                                writeln!(out, "      unknown route:  {}", p.steps.join(" -> "))
                                    .map_err(|e| e.to_string())?;
                            }
                        }
                    }
                }

                if envelope.status == EnvelopeStatus::Incomplete {
                    let _ = writeln!(
                        io::stderr(),
                        "Incomplete coverage: {} lookup(s) failed.",
                        envelope.coverage.failed_count
                    );
                    Ok(EXIT_INCOMPLETE)
                } else {
                    Ok(EXIT_OK)
                }
            }
            DemoCommands::Compare {
                from,
                to,
                format,
                fixtures_dir,
            } => {
                let from_id = DemoCaseId::from_str(&from).map_err(|e| e.to_string())?;
                let to_id = DemoCaseId::from_str(&to).map_err(|e| e.to_string())?;
                let dir = resolve_fixtures_dir(fixtures_dir)?;
                let envelope =
                    run_demo_compare(&dir, from_id, to_id).map_err(|e| e.to_string())?;

                match format {
                    OutputFormat::Json => write_json(&envelope)?,
                    OutputFormat::Human => {
                        let mut out = io::stdout().lock();
                        writeln!(
                            out,
                            "SAMPLE · Synthetic offline fixture comparison ({} -> {})",
                            from_id.as_str(),
                            to_id.as_str()
                        )
                        .map_err(|e| e.to_string())?;
                        writeln!(
                            out,
                            "Overall outcome: {} | Equivalent scope: {} | Target complete: {}",
                            outcome_label(envelope.payload.overall_outcome),
                            envelope.payload.equivalent_scope,
                            envelope.coverage.complete
                        )
                        .map_err(|e| e.to_string())?;
                        for group in &envelope.payload.groups {
                            writeln!(
                                out,
                                "  - [{}] {}/{} ({})",
                                outcome_label(group.outcome),
                                group.ecosystem,
                                group.canonical_package,
                                group.advisory_id
                            )
                            .map_err(|e| e.to_string())?;
                            writeln!(out, "      {}", group.reason).map_err(|e| e.to_string())?;
                            if !group.target_affected_routes.is_empty() {
                                writeln!(
                                    out,
                                    "      remaining: {}",
                                    group.target_affected_routes.join(", ")
                                )
                                .map_err(|e| e.to_string())?;
                            }
                            if !group.resolved_routes.is_empty() {
                                writeln!(
                                    out,
                                    "      resolved:  {}",
                                    group.resolved_routes.join(", ")
                                )
                                .map_err(|e| e.to_string())?;
                            }
                            if !group.target_unknown_routes.is_empty() {
                                writeln!(
                                    out,
                                    "      unknown:   {}",
                                    group.target_unknown_routes.join(", ")
                                )
                                .map_err(|e| e.to_string())?;
                            }
                        }
                    }
                }

                if envelope.status == EnvelopeStatus::Incomplete {
                    let _ = writeln!(
                        io::stderr(),
                        "Comparison unverified: target coverage is incomplete."
                    );
                    Ok(EXIT_INCOMPLETE)
                } else {
                    Ok(EXIT_OK)
                }
            }
        },
        Commands::Plan {
            path,
            mode,
            consent_file,
            advisory_dataset,
            format,
        } => {
            let scan_mode = match mode.as_str() {
                "local-only" | "local_only" => ScanMode::LocalOnly,
                "online" | "authorized_online" => ScanMode::AuthorizedOnline,
                other => return Err(format!("Invalid scan mode '{other}'.")),
            };
            let consent = match consent_file {
                Some(cf) => {
                    let pk = project_key_for_root(&path).map_err(|e| e.to_string())?;
                    Some(load_external_consent_file(&path, &cf, &pk).map_err(|e| e.to_string())?)
                }
                None => None,
            };
            let dataset = match advisory_dataset {
                Some(ds) => Some(OfflineDatasetLookup::load(&ds).map_err(|e| e.to_string())?),
                None => None,
            };
            let lookup_ref: Option<&dyn philon_radar_core::AdvisoryLookup> = dataset
                .as_ref()
                .map(|d| d as &dyn philon_radar_core::AdvisoryLookup);
            let cancel = CancellationFlag::new();
            let envelope = run_repository_scan(RepositoryScanOptions {
                root: &path,
                mode: scan_mode,
                check_installed: false,
                destination: OSV_API_DESTINATION,
                consent_policy: consent.as_ref(),
                lookup: lookup_ref,
                storage: None,
                cancel: &cancel,
            })
            .map_err(|e| e.to_string())?;
            let plan = build_upgrade_plan(&envelope.payload, lookup_ref, consent.as_ref());
            let mut out = io::stdout().lock();
            match format {
                OutputFormat::Json => {
                    let json = serde_json::to_string_pretty(&plan).map_err(|e| e.to_string())?;
                    writeln!(out, "{json}").map_err(|e| e.to_string())?;
                }
                OutputFormat::Human => {
                    writeln!(out, "Upgrade plan ({} group(s))", plan.groups.len())
                        .map_err(|e| e.to_string())?;
                    writeln!(out, "{}", plan.read_only_guarantee).map_err(|e| e.to_string())?;
                    for g in &plan.groups {
                        writeln!(
                            out,
                            "- {} -> {} ({})",
                            g.direct_parent,
                            g.target_package,
                            g.current_versions.join(", ")
                        )
                        .map_err(|e| e.to_string())?;
                    }
                }
            }
            if !envelope.coverage.complete {
                Ok(EXIT_INCOMPLETE)
            } else {
                Ok(EXIT_OK)
            }
        }
        Commands::Compare { from, to, db, format } => {
            let store = Storage::open(&db).map_err(|e| e.to_string())?;
            let cmp = compare_persisted_snapshots(&store, &from, &to, &from, &to)
                .map_err(|e| e.to_string())?;
            let mut out = io::stdout().lock();
            match format {
                OutputFormat::Json => {
                    let json = serde_json::to_string_pretty(&cmp).map_err(|e| e.to_string())?;
                    writeln!(out, "{json}").map_err(|e| e.to_string())?;
                }
                OutputFormat::Human => {
                    writeln!(out, "Comparison {} -> {}: {:?}", from, to, cmp.overall_outcome)
                        .map_err(|e| e.to_string())?;
                    for note in &cmp.local_drift_notes {
                        writeln!(out, "  Drift: {note}").map_err(|e| e.to_string())?;
                    }
                }
            }
            if cmp.overall_outcome == ComparisonOutcome::Unverified {
                Ok(EXIT_INCOMPLETE)
            } else {
                Ok(EXIT_OK)
            }
        }
        Commands::Export {
            input,
            output,
            scanned_root,
            report_format,
            overwrite,
            include_relative_paths,
        } => {
            let env=read_scan(&input)?;
            let fmt = match report_format.as_str() {
                "json" => ReportFormat::Json,
                "markdown" | "md" => ReportFormat::Markdown,
                other => return Err(format!("Unsupported report format '{other}'.")),
            };
            let opts = ReportExportOptions {
                format: fmt,
                scope_label: env.coverage.scope_description.clone(),
                include_relative_paths,
                include_decisions: false,
                include_comparison: false,
            };
            let portable = build_portable_report(&env.payload, &env.coverage, &[], None, &opts);
            let rendered = match fmt {
                ReportFormat::Json => {
                    serde_json::to_string_pretty(&portable).map_err(|e| e.to_string())?
                }
                ReportFormat::Markdown => render_markdown_report(&portable),
            };
            write_report_atomically(&output, scanned_root.as_deref(), &rendered, overwrite, None)
                .map_err(|e| e.to_string())?;
            let _ = writeln!(io::stdout(), "Exported redacted report to {}", output.display());
            Ok(EXIT_OK)
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            let _ = writeln!(io::stderr(), "Error: {message}");
            ExitCode::from(EXIT_ERROR)
        }
    }
}
