use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use philon_radar_core::{
    LocalObservation, LocalObservationStatus, Occurrence, RelativeSourceLocation,
    SourceClassification,
};
use serde::{Deserialize, Serialize};

const MAX_PACKAGE_JSON_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Deserialize)]
struct InstalledManifest {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    version: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriftSummary {
    pub checked: usize,
    pub matched: usize,
    pub different: usize,
    pub not_found_in_scope: usize,
    pub unreadable: usize,
    pub unchecked: usize,
    pub observed_lookup_keys: Vec<String>,
}

/// Opt-in local installation check reading ONLY expected `node_modules/.../package.json` metadata
/// under the canonical project root. Rejects out-of-root symlinks and never executes project code.
pub fn observe_installed_npm(
    root: &Path,
    occurrences: &mut [Occurrence],
    observed_at: &str,
) -> DriftSummary {
    let mut summary = DriftSummary::default();
    let Ok(canonical_root) = fs::canonicalize(root) else {
        for occ in occurrences.iter_mut() {
            if occ.relative_locator.is_empty() {
                continue;
            }
            summary.unchecked += 1;
            occ.observation = Some(LocalObservation {
                installed_version: None,
                matches_lockfile: None,
                status: Some(LocalObservationStatus::Unchecked),
                observed_name: None,
                observed_lookup_key: None,
                observed_at: observed_at.to_string(),
                source_location: RelativeSourceLocation::new(
                    format!("{}/package.json", occ.relative_locator),
                    None,
                    None,
                    None,
                )
                .unwrap_or(RelativeSourceLocation {
                    file: "package.json".to_string(),
                    line: None,
                    column: None,
                    locator: None,
                }),
                note: Some("Project root could not be accessed.".to_string()),
            });
        }
        return summary;
    };

    for occ in occurrences.iter_mut() {
        if occ.relative_locator.is_empty() || !occ.relative_locator.contains("node_modules/") {
            continue;
        }
        let rel_pkg_json = format!("{}/package.json", occ.relative_locator);
        let source_location = RelativeSourceLocation::new(&rel_pkg_json, None, None, None)
            .unwrap_or(RelativeSourceLocation {
                file: "package.json".to_string(),
                line: None,
                column: None,
                locator: None,
            });
        let candidate = canonical_root.join(&rel_pkg_json);

        // Verify existence and symlink containment strictly BEFORE reading.
        match fs::symlink_metadata(&candidate) {
            Ok(_) => {}
            Err(_) => {
                // Also verify the package directory itself is not an escaping symlink.
                let pkg_dir = canonical_root.join(&occ.relative_locator);
                if let Ok(dir_meta) = fs::symlink_metadata(&pkg_dir) {
                    if dir_meta.file_type().is_symlink() {
                        let escapes = fs::canonicalize(&pkg_dir)
                            .map(|c| !c.starts_with(&canonical_root))
                            .unwrap_or(true);
                        if escapes {
                            summary.checked += 1;
                            summary.unreadable += 1;
                            occ.observation = Some(LocalObservation {
                                installed_version: None,
                                matches_lockfile: None,
                                status: Some(LocalObservationStatus::Unreadable),
                                observed_name: None,
                                observed_lookup_key: None,
                                observed_at: observed_at.to_string(),
                                source_location,
                                note: Some(
                                    "symlink_escape: Package link points outside the selected project root."
                                        .to_string(),
                                ),
                            });
                            continue;
                        }
                    }
                }
                summary.checked += 1;
                summary.not_found_in_scope += 1;
                occ.observation = Some(LocalObservation {
                    installed_version: None,
                    matches_lockfile: None,
                    status: Some(LocalObservationStatus::NotFoundInScope),
                    observed_name: None,
                    observed_lookup_key: None,
                    observed_at: observed_at.to_string(),
                    source_location,
                    note: Some(
                        "Not found inside this folder's node_modules (does not prove machine-wide absence)."
                            .to_string(),
                    ),
                });
                continue;
            }
        };

        let canonical_file = match fs::canonicalize(&candidate) {
            Ok(c) if c.starts_with(&canonical_root) && c.is_file() => c,
            _ => {
                summary.checked += 1;
                summary.unreadable += 1;
                occ.observation = Some(LocalObservation {
                    installed_version: None,
                    matches_lockfile: None,
                    status: Some(LocalObservationStatus::Unreadable),
                    observed_name: None,
                    observed_lookup_key: None,
                    observed_at: observed_at.to_string(),
                    source_location,
                    note: Some(
                        "symlink_escape: Expected a regular package.json within the selected project root."
                            .to_string(),
                    ),
                });
                continue;
            }
        };

        let mut raw = String::new();
        let read_res = File::open(&canonical_file).and_then(|f| {
            f.take(MAX_PACKAGE_JSON_BYTES.saturating_add(1))
                .read_to_string(&mut raw)
        });
        if read_res.is_err() || raw.len() as u64 > MAX_PACKAGE_JSON_BYTES {
            summary.checked += 1;
            summary.unreadable += 1;
            occ.observation = Some(LocalObservation {
                installed_version: None,
                matches_lockfile: None,
                status: Some(LocalObservationStatus::Unreadable),
                observed_name: None,
                observed_lookup_key: None,
                observed_at: observed_at.to_string(),
                source_location,
                note: Some("Installed package.json could not be read within size bounds.".to_string()),
            });
            continue;
        }

        let manifest = match serde_json::from_str::<InstalledManifest>(&raw) {
            Ok(m) if m.name.as_deref().is_some_and(|name| !name.is_empty())
                && m.version.as_deref().is_some_and(|v| !v.is_empty()) => m,
            _ => {
                summary.checked += 1;
                summary.unreadable += 1;
                occ.observation = Some(LocalObservation {
                    installed_version: None,
                    matches_lockfile: None,
                    status: Some(LocalObservationStatus::Unreadable),
                    observed_name: None,
                    observed_lookup_key: None,
                    observed_at: observed_at.to_string(),
                    source_location,
                    note: Some("Installed package.json needs a readable name and version.".to_string()),
                });
                continue;
            }
        };

        let obs_name = manifest.name.map(|n| n.to_ascii_lowercase());
        let obs_ver = manifest.version;
        let locked_ver = occ.version.exact_value();

        let name_matches = obs_name.as_deref() == Some(occ.canonical_name.as_str());
        let version_matches = match (locked_ver, obs_ver.as_deref()) {
            (Some(l), Some(o)) => l == o,
            _ => false,
        };

        summary.checked += 1;
        if name_matches && version_matches {
            summary.matched += 1;
            occ.observation = Some(LocalObservation {
                installed_version: obs_ver,
                matches_lockfile: Some(true),
                status: Some(LocalObservationStatus::Matched),
                observed_name: obs_name,
                observed_lookup_key: None,
                observed_at: observed_at.to_string(),
                source_location,
                note: None,
            });
        } else {
            summary.different += 1;
            // Create a separate lookup key ONLY when the package is proven public.
            let observed_lookup_key = if name_matches && occ.source_classification == SourceClassification::PublicRegistry {
                obs_ver.as_deref().map(|v| {
                    let pkg = obs_name.as_deref().unwrap_or(&occ.canonical_name);
                    let key = format!("{}/{}@{v}", occ.ecosystem, pkg);
                    if !summary.observed_lookup_keys.contains(&key) {
                        summary.observed_lookup_keys.push(key.clone());
                    }
                    key
                })
            } else {
                None
            };
            occ.observation = Some(LocalObservation {
                installed_version: obs_ver,
                matches_lockfile: Some(false),
                status: Some(LocalObservationStatus::Different),
                observed_name: obs_name,
                observed_lookup_key,
                observed_at: observed_at.to_string(),
                source_location,
                note: Some("Installed copy differs from the locked version or package identity.".to_string()),
            });
        }
    }

    summary
}
