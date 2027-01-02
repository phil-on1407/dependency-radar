//! Preview a replacement lockfile in memory. Never persist or authorize a candidate scan.
use crate::scan::{project_key_for_root, read_inventory};
use philon_radar_core::{DependencyEdge, DiagnosticLevel, EdgeTarget, Occurrence, ScanReport};
use philon_radar_local::{
    discover_repository, discovery::supported_input, read_bounded_file, CancellationFlag,
    DiscoveryLimits, RecognizedFormat::*,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Serialize)]
pub struct Changes {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub issues: Vec<String>,
}

fn inventory(nodes: &[Occurrence], edges: &[DependencyEdge]) -> BTreeMap<String, usize> {
    let labels: BTreeMap<_, _> = nodes
        .iter()
        .map(|o| {
            (
                &o.id,
                format!(
                    "{}/{}@{}",
                    o.ecosystem,
                    o.canonical_name,
                    o.version.exact_value().unwrap_or("?")
                ),
            )
        })
        .collect();
    let mut result = BTreeMap::new();
    let mut linked = BTreeSet::new();
    for e in edges {
        if let EdgeTarget::Occurrence { id } = &e.target {
            if let (Some(parent), Some(child)) = (labels.get(&e.parent_id), labels.get(id)) {
                linked.insert(id);
                *result
                    .entry(format!("{parent} → {child} ({:?})", e.kind))
                    .or_default() += 1;
            }
        }
    }
    for o in nodes
        .iter()
        .filter(|o| !o.relative_locator.is_empty() && !linked.contains(&o.id))
    {
        *result
            .entry(format!("{} · {}", o.workspace, labels[&o.id]))
            .or_default() += 1;
    }
    result
}

pub fn compare(
    base: &ScanReport,
    root: &Path,
    relative: &str,
    selected: &Path,
) -> Result<Changes, String> {
    let key = &base.scan.project_key;
    let name = Path::new(relative)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Invalid lockfile.")?;
    if base.scan.is_sample
        || base.scan.canceled
        || project_key_for_root(root).as_ref().ok() != Some(key)
        || !base.scan.lockfile_hashes.contains_key(relative)
        || selected.file_name() != Some(name.as_ref())
        || selected.is_symlink()
        || !matches!(
            supported_input(relative),
            Some(
                NpmLockfile
                    | RubyGemsLockfile
                    | PnpmLockfile
                    | YarnLockfile
                    | ComposerLockfile
                    | Pylock
                    | UvLockfile
                    | PoetryLockfile
                    | CargoLockfile
                    | GradleLockfile
                    | NugetPackagesLock
                    | DartPubspecLock
            )
        )
    {
        return Err(
            "Select a supported replacement with the same filename for this local scan.".into(),
        );
    }
    let limits = DiscoveryLimits::default();
    let replacement = read_bounded_file(
        selected.parent().ok_or("Invalid selection.")?,
        name,
        limits.max_file_bytes,
    )
    .map_err(|_| "Cannot read the selected lockfile.")?;
    let cancel = CancellationFlag::new();
    let preview =
        discover_repository(root, limits, &cancel).map_err(|_| "Cannot inspect project files.")?;
    let (candidate, hashes) = read_inventory(
        |path| {
            if path == relative {
                Ok(replacement.clone())
            } else {
                read_bounded_file(root, path, limits.max_file_bytes).map_err(|e| e.to_string())
            }
        },
        key,
        &preview.supported_files,
        &cancel,
        |_| {},
    );
    if !hashes.contains_key(relative)
        || hashes.len() != base.scan.lockfile_hashes.len()
        || hashes.iter().any(|(path, digest)| {
            path != relative && base.scan.lockfile_hashes.get(path) != Some(digest)
        })
    {
        return Err(
            "Other dependency files changed. Rescan before comparing a replacement.".into(),
        );
    }
    if candidate
        .issues
        .iter()
        .any(|i| i.level == DiagnosticLevel::Error)
        || !preview.unavailable_entries.is_empty()
    {
        return Err("Incomplete inventory. Check the selected lockfile and project inputs.".into());
    }
    let before = inventory(&base.occurrences, &base.edges);
    let after = inventory(&candidate.occurrences, &candidate.edges);
    let diff = |a: &BTreeMap<String, usize>, b: &BTreeMap<String, usize>| {
        a.iter()
            .filter_map(|(k, n)| {
                let count = n.saturating_sub(*b.get(k).unwrap_or(&0));
                (count > 0).then(|| format!("{count} × {k}"))
            })
            .collect()
    };
    Ok(Changes {
        removed: diff(&before, &after),
        added: diff(&after, &before),
        issues: candidate.issues.into_iter().map(|i| i.code).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use philon_radar_core::{ScanMode, OSV_API_DESTINATION};
    #[test]
    fn substitution_changes_only_candidate_in_memory() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("app");
        std::fs::create_dir(&root).unwrap();
        let name = "package-lock.json";
        let old = r#"{"name":"app","lockfileVersion":3,"packages":{"":{"name":"app","dependencies":{"a":"1.0.0"}},"node_modules/a":{"version":"1.0.0","resolved":"https://registry.npmjs.org/a/-/a-1.0.0.tgz"}}}"#;
        std::fs::write(root.join(name), old).unwrap();
        let base = crate::run_repository_scan(crate::RepositoryScanOptions {
            root: &root,
            mode: ScanMode::LocalOnly,
            check_installed: false,
            destination: OSV_API_DESTINATION,
            consent_policy: None,
            lookup: None,
            storage: None,
            cancel: &CancellationFlag::new(),
        })
        .unwrap();
        let new = temp.path().join(name);
        std::fs::write(&new, old.replace("1.0.0", "1.0.1")).unwrap();
        let diff = compare(&base.payload, &root, name, &new).unwrap();
        assert!(diff.removed[0].contains("a@1.0.0") && diff.added[0].contains("a@1.0.1"));
        assert_eq!(std::fs::read_to_string(root.join(name)).unwrap(), old);
        assert!(compare(&base.payload, &root, name, &temp.path().join(".env")).is_err());
        std::fs::write(root.join("package.json"), "{}").unwrap();
        assert!(compare(&base.payload, &root, name, &new).is_err());
    }
}
