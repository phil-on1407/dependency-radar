use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use philon_radar_core::{
    validate_advisory_destination, Advisory, AdvisoryLookup, ConsentDuration, DependencyPath,
    LookupError, LookupKey, LookupResult, ProjectConsentPolicy, SourceFreshness, SourceStatus,
    OSV_API_DESTINATION,
};
use philon_radar_local::{
    discover_repository, read_bounded_file, CancellationFlag, DiscoveryLimits, RecognizedFormat,
};
use philon_radar_parsers::{parse_npm_workspace_lockfiles, DEFAULT_MAX_PATHS_PER_TARGET};
use serde::{Deserialize, Serialize};

use crate::EngineError;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawDatasetResponse {
    status: String,
    #[serde(default)]
    ids: Vec<String>,
    #[serde(default)]
    reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAdvisoryDataset {
    revision: String,
    #[serde(default)]
    responses: BTreeMap<String, RawDatasetResponse>,
    #[serde(default)]
    advisories: Vec<Advisory>,
}

/// Deterministic offline dataset adapter distinct from demo fixtures, used for mocked CI runs.
pub struct OfflineDatasetLookup {
    revision: String,
    responses: BTreeMap<String, RawDatasetResponse>,
    advisories: BTreeMap<String, Advisory>,
}

impl OfflineDatasetLookup {
    pub fn load(path: &Path) -> Result<Self, EngineError> {
        let raw = fs::read_to_string(path)
            .map_err(|e| EngineError::Lookup(format!("Failed to read advisory dataset: {e}")))?;
        let parsed: RawAdvisoryDataset = serde_json::from_str(&raw)
            .map_err(|e| EngineError::Lookup(format!("Invalid advisory dataset JSON: {e}")))?;
        let mut advisories = BTreeMap::new();
        for adv in parsed.advisories {
            advisories.insert(adv.id.clone(), adv);
        }
        Ok(Self {
            revision: parsed.revision,
            responses: parsed.responses,
            advisories,
        })
    }
}

impl AdvisoryLookup for OfflineDatasetLookup {
    fn source_status(&self) -> SourceStatus {
        SourceStatus {
            source_id: "offline-dataset".to_string(),
            display_name: "Offline Advisory Dataset".to_string(),
            revision: Some(self.revision.clone()),
            freshness: SourceFreshness::Fresh,
            updated_at: None,
            is_sample: false,
            note: Some("Deterministic user-supplied offline dataset.".to_string()),
        }
    }

    fn query_keys(&self, keys: &[LookupKey]) -> BTreeMap<String, LookupResult> {
        let mut out = BTreeMap::new();
        for key in keys {
            let formatted = key.formatted();
            match self.responses.get(&formatted) {
                Some(entry) if entry.status == "ok" => {
                    out.insert(
                        formatted,
                        LookupResult::Ok {
                            advisory_ids: entry.ids.clone(),
                        },
                    );
                }
                Some(entry) if entry.status == "timeout" || entry.status == "failed" => {
                    out.insert(
                        formatted,
                        LookupResult::Failed {
                            reason: entry
                                .reason
                                .clone()
                                .unwrap_or_else(|| "Dataset marked lookup failed.".to_string()),
                            retryable: true,
                        },
                    );
                }
                Some(_) | None => {
                    out.insert(
                        formatted,
                        LookupResult::Failed {
                            reason: "Key absent from offline dataset.".to_string(),
                            retryable: false,
                        },
                    );
                }
            }
        }
        out
    }

    fn fetch_advisory(&self, id: &str) -> Result<Advisory, LookupError> {
        self.advisories
            .get(id)
            .cloned()
            .ok_or_else(|| LookupError::NotFound { id: id.to_string() })
    }

    fn retry_key(&self, key: &LookupKey) -> LookupResult {
        self.query_keys(&[key.clone()])
            .remove(&key.formatted())
            .unwrap()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExternalConsentFile {
    #[serde(default = "default_osv_dest")]
    destination: String,
    #[serde(default)]
    approved_keys: Vec<String>,
    #[serde(default)]
    revoked: bool,
}

fn default_osv_dest() -> String {
    OSV_API_DESTINATION.to_string()
}

/// Loads a user-reviewed consent policy JSON file and rejects any file located inside the
/// untrusted target repository (a scanned project may never grant its own outbound consent).
pub fn load_external_consent_file(
    target_root: &Path,
    consent_path: &Path,
    project_key: &str,
) -> Result<ProjectConsentPolicy, EngineError> {
    let canon_root = fs::canonicalize(target_root)
        .map_err(|e| EngineError::Lookup(format!("Cannot access target root: {e}")))?;
    let canon_consent = fs::canonicalize(consent_path)
        .map_err(|e| EngineError::Lookup(format!("Cannot access consent file: {e}")))?;
    if canon_consent.starts_with(&canon_root) {
        return Err(EngineError::Lookup(
            "Consent policy file must reside outside the scanned target repository.".to_string(),
        ));
    }

    let raw = fs::read_to_string(&canon_consent)
        .map_err(|e| EngineError::Lookup(format!("Failed to read consent file: {e}")))?;
    let parsed: ExternalConsentFile = serde_json::from_str(&raw)
        .map_err(|e| EngineError::Lookup(format!("Invalid consent file JSON: {e}")))?;
    let valid_dest = validate_advisory_destination(&parsed.destination)
        .map_err(|e| EngineError::Lookup(e.to_string()))?;

    Ok(ProjectConsentPolicy {
        project_key: project_key.to_string(),
        destination: valid_dest,
        duration: ConsentDuration::OneTime,
        approved_keys: parsed.approved_keys.into_iter().collect(),
        revoked: parsed.revoked,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplainedOccurrence {
    pub relative_locator: String,
    pub canonical_name: String,
    pub version: String,
    pub paths: Vec<DependencyPath>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplainReport {
    pub query_package: String,
    pub project_name: String,
    pub physical_copies: usize,
    pub logical_routes: usize,
    pub occurrences: Vec<ExplainedOccurrence>,
}

/// Explains every physical copy and logical root-to-package route for `package_name`.
pub fn explain_package_paths(root: &Path, package_name: &str) -> Result<ExplainReport, EngineError> {
    let limits = DiscoveryLimits::default();
    let preview = discover_repository(root, limits, &CancellationFlag::new())
        .map_err(|e| EngineError::Lookup(e.to_string()))?;

    let mut manifests_by_dir: BTreeMap<String, String> = BTreeMap::new();
    let mut lockfiles_by_dir: BTreeMap<String, String> = BTreeMap::new();
    for file in &preview.supported_files {
        let dir = file
            .relative_path
            .rsplit_once('/')
            .map(|(d, _)| d.to_string())
            .unwrap_or_else(|| ".".to_string());
        if let Ok(content) = read_bounded_file(root, &file.relative_path, limits.max_file_bytes) {
            match file.format {
                Some(RecognizedFormat::NpmLockfile) => {
                    lockfiles_by_dir.insert(dir, content);
                }
                Some(RecognizedFormat::NpmManifest) => {
                    manifests_by_dir.insert(dir, content);
                }
                _ => {}
            }
        }
    }

    let mut dirs = std::collections::BTreeSet::new();
    dirs.extend(manifests_by_dir.keys().cloned());
    dirs.extend(lockfiles_by_dir.keys().cloned());

    let mut inputs = Vec::new();
    for dir in dirs {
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

    let project_key = crate::project_key_for_root(root)?;
    let inventory = parse_npm_workspace_lockfiles(&project_key, &borrowed);
    let target = package_name.trim().to_ascii_lowercase();

    let mut explained = Vec::new();
    let mut total_routes = 0usize;
    for occ in &inventory.occurrences {
        if occ.relative_locator.is_empty() {
            continue;
        }
        if occ.canonical_name.eq_ignore_ascii_case(&target)
            || occ.original_name.eq_ignore_ascii_case(&target)
        {
            let (paths, truncated) =
                inventory.paths_to_occurrence(&occ.id, DEFAULT_MAX_PATHS_PER_TARGET);
            total_routes += paths.len();
            explained.push(ExplainedOccurrence {
                relative_locator: occ.relative_locator.clone(),
                canonical_name: occ.canonical_name.clone(),
                version: occ.version.exact_value().unwrap_or("unresolved").to_string(),
                paths,
                truncated,
            });
        }
    }

    let portable_project_name = if !inventory.project_name.is_empty()
        && inventory.project_name != "unknown"
        && inventory.project_name != "workspace"
    {
        inventory.project_name
    } else {
        "project".to_string()
    };

    Ok(ExplainReport {
        query_package: package_name.to_string(),
        project_name: portable_project_name,
        physical_copies: explained.len(),
        logical_routes: total_routes,
        occurrences: explained,
    })
}
