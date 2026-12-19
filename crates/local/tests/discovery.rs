use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use philon_radar_local::{
    discover_repository, read_bounded_file, CancellationFlag, DiscoveredEntryStatus,
    DiscoveryLimits, RecognizedFormat,
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempTree {
    path: PathBuf,
    #[cfg(unix)]
    restore_perms: Vec<PathBuf>,
}

impl TempTree {
    fn new(label: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "philon_radar_test_{label}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self {
            path: dir,
            #[cfg(unix)]
            restore_perms: Vec::new(),
        }
    }

    fn write(&self, rel: &str, content: &str) -> PathBuf {
        let full = self.path.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&full, content).unwrap();
        full
    }
}

impl Drop for TempTree {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for p in &self.restore_perms {
                let _ = fs::set_permissions(p, fs::Permissions::from_mode(0o755));
            }
        }
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn snapshot_tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, cur: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        let Ok(entries) = fs::read_dir(cur) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).unwrap();
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                walk(base, &path, out);
            } else if meta.is_file() {
                let rel = path.strip_prefix(base).unwrap().to_string_lossy().to_string();
                out.insert(rel, fs::read(&path).unwrap_or_default());
            }
        }
    }
    let mut map = BTreeMap::new();
    walk(root, root, &mut map);
    map
}

#[test]
fn discovers_nested_projects_and_excludes_secrets_without_mutation() {
    let tree = TempTree::new("nested");
    tree.write("package.json", r#"{"name":"root"}"#);
    tree.write("package-lock.json", r#"{"lockfileVersion":3,"packages":{"":{}}}"#);
    tree.write("apps/web/package-lock.json", r#"{"lockfileVersion":3,"packages":{"":{}}}"#);
    tree.write("services/api/Gemfile.lock", "GEM\n");
    tree.write("node_modules/ignored/package.json", r#"{"name":"ignored"}"#);
    tree.write(".env", "SECRET_CANARY=CANARY_ENV_TOKEN_DO_NOT_READ");
    tree.write("keys/secret.key", "CANARY_KEY_MATERIAL");

    let before = snapshot_tree(&tree.path);
    let preview = discover_repository(&tree.path, DiscoveryLimits::default(), &CancellationFlag::new())
        .expect("discovery succeeds");
    let after = snapshot_tree(&tree.path);

    // Prove zero mutation.
    assert_eq!(before, after);
    assert!(!preview.canceled);

    let sup: Vec<&str> = preview
        .supported_files
        .iter()
        .map(|f| f.relative_path.as_str())
        .collect();
    assert_eq!(
        sup,
        vec!["apps/web/package-lock.json", "package-lock.json", "package.json"]
    );

    assert_eq!(preview.unsupported_files.len(), 1);
    assert_eq!(
        preview.unsupported_files[0].format,
        Some(RecognizedFormat::RubyGemsLockfile)
    );
    assert!(preview
        .excluded_entries
        .iter()
        .any(|e| e.relative_path == "node_modules" && e.status == DiscoveredEntryStatus::Excluded));
    assert!(preview
        .excluded_entries
        .iter()
        .any(|e| e.relative_path == ".env" && e.status == DiscoveredEntryStatus::Excluded));

    // Confirm zero canary strings or absolute paths leak into portable JSON output.
    let encoded = serde_json::to_string(&preview).unwrap();
    assert!(!encoded.contains("CANARY_ENV_TOKEN_DO_NOT_READ"));
    assert!(!encoded.contains("CANARY_KEY_MATERIAL"));
    assert!(!encoded.contains(&tree.path.to_string_lossy().to_string()));
}

#[cfg(unix)]
#[test]
fn blocks_symlink_escape_and_handles_permission_denied() {
    use std::os::unix::fs::{symlink, PermissionsExt};

    let outside = TempTree::new("outside");
    let canary_file = outside.write("package-lock.json", "CANARY_OUTSIDE_SECRET");

    let mut tree = TempTree::new("escape");
    tree.write("package.json", r#"{"name":"safe"}"#);
    symlink(&canary_file, tree.path.join("package-lock.json")).unwrap();

    // Denied subdirectory (skip chmod assertion if running as root).
    let denied_dir = tree.path.join("restricted");
    fs::create_dir_all(&denied_dir).unwrap();
    fs::write(denied_dir.join("package-lock.json"), "{}").unwrap();
    fs::set_permissions(&denied_dir, fs::Permissions::from_mode(0o000)).unwrap();
    tree.restore_perms.push(denied_dir.clone());

    let preview = discover_repository(&tree.path, DiscoveryLimits::default(), &CancellationFlag::new())
        .expect("discovery handles gaps gracefully");

    assert!(preview
        .unavailable_entries
        .iter()
        .any(|e| e.relative_path == "package-lock.json"
            && e.reason.as_deref().unwrap_or("").contains("symlink_escape")));
    assert!(read_bounded_file(&tree.path, "package-lock.json", 1024).is_err());
    assert!(read_bounded_file(&tree.path, ".env", 1024).is_err());
}

#[test]
fn respects_size_limit_and_cancellation() {
    let tree = TempTree::new("limits");
    tree.write("package-lock.json", &"x".repeat(2048));
    let preview = discover_repository(
        &tree.path,
        DiscoveryLimits {
            max_depth: 8,
            max_files: 100,
            max_file_bytes: 512,
        },
        &CancellationFlag::new(),
    )
    .unwrap();
    assert_eq!(preview.supported_files.len(), 0);
    assert_eq!(preview.unavailable_entries.len(), 1);
    assert!(preview.unavailable_entries[0]
        .reason
        .as_deref()
        .unwrap_or("")
        .contains("size limit"));

    let flag = CancellationFlag::new();
    flag.cancel();
    let canceled = discover_repository(&tree.path, DiscoveryLimits::default(), &flag).unwrap();
    assert!(canceled.canceled);
    assert!(canceled.issues.iter().any(|i| i.code == "discovery_canceled"));
}
