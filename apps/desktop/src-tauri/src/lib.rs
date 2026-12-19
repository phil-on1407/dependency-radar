use std::path::PathBuf;
use std::str::FromStr;

use philon_radar_core::{
    app_info, build_outbound_preview, AppInfo, ComparisonReport, DemoCaseId, OutboundPreview,
    ProtocolEnvelope, ScanMode, ScanReport, OSV_API_DESTINATION,
};
use philon_radar_engine::{
    run_demo_compare, run_demo_scan, run_repository_scan, RepositoryScanOptions,
};
use philon_radar_local::{discover_repository, CancellationFlag, DiscoveryLimits, DiscoveryPreview};

fn resolve_fixtures_dir() -> Result<PathBuf, String> {
    // Development workspace location (relative to apps/desktop/src-tauri).
    let dev_candidate = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/scan-cases");
    if dev_candidate.is_dir() {
        return Ok(dev_candidate);
    }
    let cwd_candidate = PathBuf::from("examples/scan-cases");
    if cwd_candidate.is_dir() {
        return Ok(cwd_candidate);
    }
    Err("Sample fixture directory (examples/scan-cases) was not found.".to_string())
}

mod commands {
    use super::*;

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
            std::path::Path::new(&root_path),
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
        let scan_mode = match mode.as_str() {
            "local_only" | "local-only" => ScanMode::LocalOnly,
            "authorized_online" | "online" => ScanMode::AuthorizedOnline,
            other => return Err(format!("Invalid scan mode '{other}'.")),
        };
        let cancel = CancellationFlag::new();
        run_repository_scan(RepositoryScanOptions {
            root: std::path::Path::new(&root_path),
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
            root: std::path::Path::new(&root_path),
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
}

pub use commands::{
    demo_compare, demo_scan, discover_project, get_app_info, preview_outbound_consent, scan_project,
};

/// Builds and runs the Tauri 2 desktop application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::demo_scan,
            commands::demo_compare,
            commands::discover_project,
            commands::scan_project,
            commands::preview_outbound_consent
        ])
        .run(tauri::generate_context!())
        .expect("error while running Dependency Radar desktop application");
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
