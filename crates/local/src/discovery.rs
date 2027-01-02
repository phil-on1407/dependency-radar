use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use philon_radar_core::{
    validate_relative_path, DiagnosticIssue, DiagnosticLevel, RelativeSourceLocation,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

const DEFAULT_IGNORED_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "target",
    "dist",
    "build",
    ".next",
    ".nuxt",
    ".venv",
    "venv",
    "vendor",
    ".aws",
    ".ssh",
    ".gnupg",
    "__pycache__",
];

const DEFAULT_IGNORED_SECRET_FILES: &[&str] = &[".npmrc", ".pypirc", ".netrc", "id_rsa", "id_ed25519"];

#[derive(Debug, Clone, Default)]
pub struct CancellationFlag {
    inner: Arc<AtomicBool>,
}

impl CancellationFlag {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.inner.store(true, Ordering::SeqCst);
    }

    pub fn is_canceled(&self) -> bool {
        self.inner.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryLimits {
    pub max_depth: usize,
    pub max_files: usize,
    pub max_file_bytes: u64,
}

impl Default for DiscoveryLimits {
    fn default() -> Self {
        Self {
            max_depth: 16,
            max_files: 20_000,
            max_file_bytes: 16 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecognizedFormat {
    NpmLockfile,
    NpmManifest,
    RubyGemsLockfile,
    PnpmLockfile,
    ComposerManifest,
    PythonManifest,
    CargoManifest,
    GoMod,
    GoWork,
    GoBuildList,
    JvmGraph,
    PubManifest,
    PubGraph,
    YarnLockfile,
    PipenvLockfile,
    ComposerLockfile,
    Pylock,
    UvLockfile,
    PoetryLockfile,
    CargoLockfile,
    GoSum,
    MavenPom,
    GradleLockfile,
    NugetPackagesLock,
    DartPubspecLock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveredEntryStatus {
    Supported,
    UnsupportedFormat,
    Excluded,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredFile {
    pub relative_path: String,
    pub format: Option<RecognizedFormat>,
    pub status: DiscoveredEntryStatus,
    pub size_bytes: Option<u64>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredProject {
    pub workspace_dir: String,
    pub supported_files: Vec<String>,
    pub unsupported_files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryPreview {
    pub root_display_name: String,
    pub projects: Vec<DiscoveredProject>,
    pub supported_files: Vec<DiscoveredFile>,
    pub unsupported_files: Vec<DiscoveredFile>,
    pub excluded_entries: Vec<DiscoveredFile>,
    pub unavailable_entries: Vec<DiscoveredFile>,
    pub files_inspected: usize,
    pub canceled: bool,
    pub issues: Vec<DiagnosticIssue>,
}

#[derive(Debug, Error)]
pub enum LocalError {
    #[error("Selected root is not an accessible directory.")]
    InvalidRoot,
    #[error("Path escapes the selected project root boundary.")]
    BoundaryEscape,
    #[error("Invalid relative path: {0}")]
    InvalidPath(String),
    #[error("File exceeds configured read limit ({limit} bytes).")]
    FileTooLarge { limit: u64 },
    #[error("I/O error while reading approved project file: {0}")]
    Io(String),
    #[error("Discovery was canceled.")]
    Canceled,
}

pub(crate) fn is_sensitive_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower == ".env" || lower.starts_with(".env.") {
        return true;
    }
    if DEFAULT_IGNORED_SECRET_FILES.iter().any(|s| lower == *s) {
        return true;
    }
    lower.ends_with(".pem")
        || lower.ends_with(".key")
        || lower.ends_with(".p12")
        || lower.ends_with(".pfx")
        || lower.starts_with("id_rsa")
        || lower.starts_with("id_ed25519")
}

pub(crate) fn is_ignored_dir(name: &str) -> bool {
    DEFAULT_IGNORED_DIRS.iter().any(|d| name.eq_ignore_ascii_case(d))
}

/// Keep separately selectable examples and generated releases out of parent inventories.
pub fn outside_project_scope(name: &str) -> bool {
    matches!(name, "examples" | "fixtures" | "dist-local")
}

/// Share the local input allowlist with anonymous GitHub imports.
pub fn supported_input(path: &str) -> Option<RecognizedFormat> {
    let mut parts = path.split('/').rev();
    let name = parts.next()?;
    if is_sensitive_filename(name) || parts.any(|d| is_ignored_dir(d) || is_sensitive_filename(d)) {
        return None;
    }
    classify_filename(name).filter(|(_, supported)| *supported).map(|(format, _)| format)
}

fn classify_filename(name: &str) -> Option<(RecognizedFormat, bool)> {
    match name {
        "package-lock.json" => Some((RecognizedFormat::NpmLockfile, true)),
        "package.json" => Some((RecognizedFormat::NpmManifest, true)),
        "Gemfile.lock" => Some((RecognizedFormat::RubyGemsLockfile, true)),
        "pnpm-lock.yaml" => Some((RecognizedFormat::PnpmLockfile, true)),
        "composer.json" => Some((RecognizedFormat::ComposerManifest, true)),
        "pyproject.toml" => Some((RecognizedFormat::PythonManifest, true)),
        "Cargo.toml" => Some((RecognizedFormat::CargoManifest, true)),
        "go.mod" => Some((RecognizedFormat::GoMod, true)),
        "go.work" => Some((RecognizedFormat::GoWork, true)),
        "go-build-list.json" => Some((RecognizedFormat::GoBuildList, true)),
        "jvm-graph.json" => Some((RecognizedFormat::JvmGraph, true)),
        "pubspec.yaml" => Some((RecognizedFormat::PubManifest, true)),
        "pub-deps.json" => Some((RecognizedFormat::PubGraph, true)),
        "yarn.lock" => Some((RecognizedFormat::YarnLockfile, true)),
        "Pipfile.lock" => Some((RecognizedFormat::PipenvLockfile, false)),
        "composer.lock" => Some((RecognizedFormat::ComposerLockfile, true)),
        n if philon_radar_core::is_pylock_filename(n) => Some((RecognizedFormat::Pylock, true)),
        "uv.lock" => Some((RecognizedFormat::UvLockfile, true)),
        "poetry.lock" => Some((RecognizedFormat::PoetryLockfile, true)),
        "Cargo.lock" => Some((RecognizedFormat::CargoLockfile, true)),
        "go.sum" => Some((RecognizedFormat::GoSum, true)),
        "pom.xml" => Some((RecognizedFormat::MavenPom, true)),
        "gradle.lockfile" => Some((RecognizedFormat::GradleLockfile, true)),
        "packages.lock.json" => Some((RecognizedFormat::NugetPackagesLock, true)),
        "pubspec.lock" => Some((RecognizedFormat::DartPubspecLock, true)),
        _ => None,
    }
}

fn relative_posix(root: &Path, path: &Path) -> Result<String, LocalError> {
    let rel = path
        .strip_prefix(root)
        .map_err(|_| LocalError::BoundaryEscape)?;
    let mut parts = Vec::new();
    for component in rel.components() {
        parts.push(component.as_os_str().to_string_lossy().to_string());
    }
    let joined = parts.join("/");
    if joined.is_empty() {
        return Ok(".".to_string());
    }
    validate_relative_path(&joined).map_err(|e| LocalError::InvalidPath(e.to_string()))
}

fn parent_workspace_dir(rel_file: &str) -> String {
    match rel_file.rsplit_once('/') {
        Some((dir, _)) => dir.to_string(),
        None => ".".to_string(),
    }
}

/// Discovers approved dependency files within `root` without mutating files, following
/// escaping symlinks, reading credential files, or executing any target code.
pub fn discover_repository(
    root: &Path,
    limits: DiscoveryLimits,
    cancel: &CancellationFlag,
) -> Result<DiscoveryPreview, LocalError> {
    let canonical_root = fs::canonicalize(root).map_err(|_| LocalError::InvalidRoot)?;
    if !canonical_root.is_dir() {
        return Err(LocalError::InvalidRoot);
    }

    let root_display_name = canonical_root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "project".to_string());

    let mut supported_files = Vec::new();
    let mut unsupported_files = Vec::new();
    let mut excluded_entries = Vec::new();
    let mut unavailable_entries = Vec::new();
    let mut issues = Vec::new();
    let mut seen_canonical_files: HashSet<PathBuf> = HashSet::new();
    let mut seen_canonical_dirs: HashSet<PathBuf> = HashSet::new();
    let mut files_inspected: usize = 0;
    let mut canceled = false;

    seen_canonical_dirs.insert(canonical_root.clone());

    let mut stack: Vec<(PathBuf, usize)> = vec![(canonical_root.clone(), 0)];
    while let Some((current_dir, depth)) = stack.pop() {
        if cancel.is_canceled() {
            canceled = true;
            issues.push(DiagnosticIssue {
                code: "discovery_canceled".to_string(),
                level: DiagnosticLevel::Warning,
                message: "Repository discovery was canceled before completion.".to_string(),
                location: None,
                retryable: true,
            });
            break;
        }

        if depth > limits.max_depth {
            let rel = relative_posix(&canonical_root, &current_dir).unwrap_or_else(|_| ".".to_string());
            excluded_entries.push(DiscoveredFile {
                relative_path: rel,
                format: None,
                status: DiscoveredEntryStatus::Excluded,
                size_bytes: None,
                reason: Some(format!("Exceeded max directory depth ({}).", limits.max_depth)),
            });
            continue;
        }

        let entries = match fs::read_dir(&current_dir) {
            Ok(iter) => iter,
            Err(err) => {
                let rel = relative_posix(&canonical_root, &current_dir).unwrap_or_else(|_| ".".to_string());
                unavailable_entries.push(DiscoveredFile {
                    relative_path: rel.clone(),
                    format: None,
                    status: DiscoveredEntryStatus::Unavailable,
                    size_bytes: None,
                    reason: Some(format!("Directory could not be read: {err}")),
                });
                issues.push(DiagnosticIssue {
                    code: "discovery_permission_denied".to_string(),
                    level: DiagnosticLevel::Warning,
                    message: format!("Could not read directory '{rel}'."),
                    location: RelativeSourceLocation::new(&rel, None, None, None).ok(),
                    retryable: false,
                });
                continue;
            }
        };

        let mut children: Vec<PathBuf> = Vec::new();
        for item in entries {
            match item {
                Ok(entry) => children.push(entry.path()),
                Err(err) => {
                    let rel = relative_posix(&canonical_root, &current_dir).unwrap_or_else(|_| ".".to_string());
                    unavailable_entries.push(DiscoveredFile {
                        relative_path: rel,
                        format: None,
                        status: DiscoveredEntryStatus::Unavailable,
                        size_bytes: None,
                        reason: Some(format!("Directory entry unreadable: {err}")),
                    });
                }
            }
        }
        children.sort();

        for child in children {
            if cancel.is_canceled() {
                canceled = true;
                break;
            }
            if files_inspected >= limits.max_files {
                issues.push(DiagnosticIssue {
                    code: "discovery_file_limit".to_string(),
                    level: DiagnosticLevel::Warning,
                    message: format!(
                        "Reached max file inspection limit ({}). Discovery results are partial.",
                        limits.max_files
                    ),
                    location: None,
                    retryable: false,
                });
                stack.clear();
                break;
            }

            let file_name = child
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let rel_path = match relative_posix(&canonical_root, &child) {
                Ok(p) => p,
                Err(_) => continue,
            };

            let meta = match fs::symlink_metadata(&child) {
                Ok(m) => m,
                Err(err) => {
                    unavailable_entries.push(DiscoveredFile {
                        relative_path: rel_path,
                        format: None,
                        status: DiscoveredEntryStatus::Unavailable,
                        size_bytes: None,
                        reason: Some(format!("Metadata unavailable: {err}")),
                    });
                    continue;
                }
            };

            // Check symlink containment strictly BEFORE resolving or descending.
            if meta.file_type().is_symlink() {
                match fs::canonicalize(&child) {
                    Ok(target) if target.starts_with(&canonical_root) => {
                        if target.is_dir() {
                            if seen_canonical_dirs.insert(target.clone()) {
                                stack.push((target, depth + 1));
                            }
                            continue;
                        }
                        if !seen_canonical_files.insert(target.clone()) {
                            continue;
                        }
                        let target_meta = match fs::metadata(&target) {
                            Ok(m) => m,
                            Err(err) => {
                                unavailable_entries.push(DiscoveredFile {
                                    relative_path: rel_path,
                                    format: None,
                                    status: DiscoveredEntryStatus::Unavailable,
                                    size_bytes: None,
                                    reason: Some(format!("Symlink target unreadable: {err}")),
                                });
                                continue;
                            }
                        };
                        files_inspected += 1;
                        classify_entry(
                            &file_name,
                            rel_path,
                            target_meta.len(),
                            limits.max_file_bytes,
                            &mut supported_files,
                            &mut unsupported_files,
                            &mut excluded_entries,
                            &mut unavailable_entries,
                        );
                    }
                    _ => {
                        unavailable_entries.push(DiscoveredFile {
                            relative_path: rel_path.clone(),
                            format: None,
                            status: DiscoveredEntryStatus::Unavailable,
                            size_bytes: None,
                            reason: Some(
                                "symlink_escape: Link points outside the selected root and was not followed."
                                    .to_string(),
                            ),
                        });
                        issues.push(DiagnosticIssue {
                            code: "symlink_escape".to_string(),
                            level: DiagnosticLevel::Warning,
                            message: format!(
                                "Skipped symlink '{rel_path}' because it escapes the selected project root."
                            ),
                            location: RelativeSourceLocation::new(&rel_path, None, None, None).ok(),
                            retryable: false,
                        });
                    }
                }
                continue;
            }

            if meta.is_dir() {
                if is_ignored_dir(&file_name) || (depth == 0 && outside_project_scope(&file_name)) {
                    excluded_entries.push(DiscoveredFile {
                        relative_path: rel_path,
                        format: None,
                        status: DiscoveredEntryStatus::Excluded,
                        size_bytes: None,
                        reason: Some("Excluded default directory.".to_string()),
                    });
                    continue;
                }
                let canonical_dir = match fs::canonicalize(&child) {
                    Ok(c) if c.starts_with(&canonical_root) => c,
                    _ => {
                        unavailable_entries.push(DiscoveredFile {
                            relative_path: rel_path,
                            format: None,
                            status: DiscoveredEntryStatus::Unavailable,
                            size_bytes: None,
                            reason: Some("Directory boundary could not be verified.".to_string()),
                        });
                        continue;
                    }
                };
                if seen_canonical_dirs.insert(canonical_dir.clone()) {
                    stack.push((canonical_dir, depth + 1));
                }
                continue;
            }

            if meta.is_file() {
                let canonical_file = match fs::canonicalize(&child) {
                    Ok(c) if c.starts_with(&canonical_root) => c,
                    _ => {
                        unavailable_entries.push(DiscoveredFile {
                            relative_path: rel_path,
                            format: None,
                            status: DiscoveredEntryStatus::Unavailable,
                            size_bytes: None,
                            reason: Some("File boundary could not be verified.".to_string()),
                        });
                        continue;
                    }
                };
                if !seen_canonical_files.insert(canonical_file) {
                    continue;
                }
                files_inspected += 1;
                classify_entry(
                    &file_name,
                    rel_path,
                    meta.len(),
                    limits.max_file_bytes,
                    &mut supported_files,
                    &mut unsupported_files,
                    &mut excluded_entries,
                    &mut unavailable_entries,
                );
            }
        }
    }

    supported_files.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    unsupported_files.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    excluded_entries.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    unavailable_entries.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));

    // Group recognized files into workspace / nested project entries cleanly.
    let mut project_map: BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> = BTreeMap::new();
    for file in &supported_files {
        let dir = parent_workspace_dir(&file.relative_path);
        project_map.entry(dir).or_default().0.insert(file.relative_path.clone());
    }
    for file in &unsupported_files {
        let dir = parent_workspace_dir(&file.relative_path);
        project_map.entry(dir).or_default().1.insert(file.relative_path.clone());
    }
    let projects = project_map
        .into_iter()
        .map(|(workspace_dir, (sup, unsup))| DiscoveredProject {
            workspace_dir,
            supported_files: sup.into_iter().collect(),
            unsupported_files: unsup.into_iter().collect(),
        })
        .collect();

    Ok(DiscoveryPreview {
        root_display_name,
        projects,
        supported_files,
        unsupported_files,
        excluded_entries,
        unavailable_entries,
        files_inspected,
        canceled,
        issues,
    })
}

#[allow(clippy::too_many_arguments)]
fn classify_entry(
    file_name: &str,
    rel_path: String,
    size_bytes: u64,
    max_file_bytes: u64,
    supported_files: &mut Vec<DiscoveredFile>,
    unsupported_files: &mut Vec<DiscoveredFile>,
    excluded_entries: &mut Vec<DiscoveredFile>,
    unavailable_entries: &mut Vec<DiscoveredFile>,
) {
    if is_sensitive_filename(file_name) {
        excluded_entries.push(DiscoveredFile {
            relative_path: rel_path,
            format: None,
            status: DiscoveredEntryStatus::Excluded,
            size_bytes: None,
            reason: Some("Sensitive or credential file excluded without reading.".to_string()),
        });
        return;
    }

    let Some((format, is_supported)) = classify_filename(file_name) else {
        return;
    };

    if size_bytes > max_file_bytes {
        unavailable_entries.push(DiscoveredFile {
            relative_path: rel_path,
            format: Some(format),
            status: DiscoveredEntryStatus::Unavailable,
            size_bytes: Some(size_bytes),
            reason: Some(format!(
                "File exceeds size limit ({size_bytes} > {max_file_bytes} bytes)."
            )),
        });
        return;
    }

    if is_supported {
        supported_files.push(DiscoveredFile {
            relative_path: rel_path,
            format: Some(format),
            status: DiscoveredEntryStatus::Supported,
            size_bytes: Some(size_bytes),
            reason: None,
        });
    } else {
        unsupported_files.push(DiscoveredFile {
            relative_path: rel_path,
            format: Some(format),
            status: DiscoveredEntryStatus::UnsupportedFormat,
            size_bytes: Some(size_bytes),
            reason: Some("Recognized format is not supported in this build yet.".to_string()),
        });
    }
}

/// Revalidates containment and size limits on read (protects against path replacement/TOCTOU).
pub fn read_bounded_file(
    root: &Path,
    rel_path: &str,
    max_bytes: u64,
) -> Result<String, LocalError> {
    let validated =
        validate_relative_path(rel_path).map_err(|e| LocalError::InvalidPath(e.to_string()))?;
    let file_name = Path::new(&validated)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    if is_sensitive_filename(&file_name) {
        return Err(LocalError::BoundaryEscape);
    }

    let canonical_root = fs::canonicalize(root).map_err(|_| LocalError::InvalidRoot)?;
    let candidate = canonical_root.join(&validated);
    let canonical_target = fs::canonicalize(&candidate).map_err(|e| LocalError::Io(e.to_string()))?;
    if !canonical_target.starts_with(&canonical_root) {
        return Err(LocalError::BoundaryEscape);
    }

    let meta = fs::metadata(&canonical_target).map_err(|e| LocalError::Io(e.to_string()))?;
    if !meta.is_file() { return Err(LocalError::BoundaryEscape); }
    if meta.len() > max_bytes {
        return Err(LocalError::FileTooLarge { limit: max_bytes });
    }

    let file = File::open(&canonical_target).map_err(|e| LocalError::Io(e.to_string()))?;
    let mut contents = String::new();
    file.take(max_bytes.saturating_add(1))
        .read_to_string(&mut contents)
        .map_err(|e| LocalError::Io(e.to_string()))?;
    if contents.len() as u64 > max_bytes {
        return Err(LocalError::FileTooLarge { limit: max_bytes });
    }
    Ok(contents)
}
