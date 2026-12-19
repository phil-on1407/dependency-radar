use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::discovery::CancellationFlag;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFingerprint {
    pub size: u64,
    pub sha256_hex: String,
    pub replaced: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchEventBatch {
    pub project_key: String,
    pub changed_files: Vec<PathBuf>,
    pub atomic_replacements: usize,
    pub should_refresh: bool,
}

/// Opt-in, read-only lockfile watcher with save-storm debouncing and atomic-replacement detection.
/// Uses deterministic fingerprint polling so it is cross-platform and reliable across editors/OSes.
pub struct LockfileWatcher {
    project_key: String,
    watched_paths: Vec<PathBuf>,
    last_fingerprints: BTreeMap<PathBuf, FileFingerprint>,
    pending_refresh_since_secs: Option<i64>,
    debounce_secs: i64,
    active: bool,
    cancel: CancellationFlag,
}

impl LockfileWatcher {
    pub fn new(
        project_key: impl Into<String>,
        watched_paths: Vec<PathBuf>,
        debounce_secs: i64,
        cancel: CancellationFlag,
    ) -> Self {
        let mut last_fingerprints = BTreeMap::new();
        for p in &watched_paths {
            if let Some(fp) = fingerprint_file(p) {
                last_fingerprints.insert(p.clone(), fp);
            }
        }
        Self {
            project_key: project_key.into(),
            watched_paths,
            last_fingerprints,
            pending_refresh_since_secs: None,
            debounce_secs: debounce_secs.max(1),
            active: true,
            cancel,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active && !self.cancel.is_canceled()
    }

    /// Stops watching and clears any queued refresh (called on project close or removal).
    pub fn stop(&mut self) {
        self.active = false;
        self.pending_refresh_since_secs = None;
        self.cancel.cancel();
    }

    /// Polls watched lockfiles at `now_epoch_secs`, debouncing save storms into a single refresh.
    pub fn poll(&mut self, now_epoch_secs: i64) -> WatchEventBatch {
        if !self.is_active() {
            return WatchEventBatch {
                project_key: self.project_key.clone(),
                changed_files: vec![],
                atomic_replacements: 0,
                should_refresh: false,
            };
        }

        let mut changed_files = Vec::new();
        let mut atomic_replacements = 0usize;

        for path in &self.watched_paths {
            let Some(current) = fingerprint_file(path) else {
                continue;
            };
            match self.last_fingerprints.get(path) {
                Some(prev) if prev.sha256_hex == current.sha256_hex && prev.size == current.size => {}
                Some(_) => {
                    atomic_replacements += 1;
                    changed_files.push(path.clone());
                    self.last_fingerprints.insert(path.clone(), current);
                }
                None => {
                    changed_files.push(path.clone());
                    self.last_fingerprints.insert(path.clone(), current);
                }
            }
        }

        if !changed_files.is_empty() {
            // Reset debounce window on rapid consecutive saves so save storms produce ONE refresh.
            self.pending_refresh_since_secs = Some(now_epoch_secs);
        }

        let should_refresh = match self.pending_refresh_since_secs {
            Some(since) if now_epoch_secs - since >= self.debounce_secs => {
                self.pending_refresh_since_secs = None;
                true
            }
            _ => false,
        };

        WatchEventBatch {
            project_key: self.project_key.clone(),
            changed_files,
            atomic_replacements,
            should_refresh,
        }
    }
}

fn fingerprint_file(path: &Path) -> Option<FileFingerprint> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 32 * 1024 * 1024 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Some(FileFingerprint {
        size: meta.len(),
        sha256_hex: hex::encode(hasher.finalize()),
        replaced: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static C: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn debounces_save_storms_detects_atomic_replace_and_stops_cleanly() {
        let dir = std::env::temp_dir().join(format!(
            "philon_radar_watch_{}_{}",
            std::process::id(),
            C.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let lock = dir.join("package-lock.json");
        fs::write(&lock, r#"{"lockfileVersion":3,"packages":{}}"#).unwrap();

        let mut watcher = LockfileWatcher::new("proj_w", vec![lock.clone()], 3, CancellationFlag::new());
        assert!(!watcher.poll(10).should_refresh);

        // Save storm via atomic rename replacement at t=11, t=12, t=13.
        for i in 0..3 {
            let tmp = dir.join(format!("tmp-{i}.json"));
            fs::write(&tmp, format!(r#"{{"lockfileVersion":3,"v":{i}}}"#)).unwrap();
            fs::rename(&tmp, &lock).unwrap();
            let batch = watcher.poll(11 + i);
            assert_eq!(batch.atomic_replacements, 1);
            assert!(!batch.should_refresh, "must debounce save storm");
        }

        // Still inside debounce window at t=15 (last save at t=13, debounce=3 -> fires at t=16).
        assert!(!watcher.poll(15).should_refresh);
        assert!(watcher.poll(16).should_refresh);
        // Queue cleared -> next poll does not re-trigger.
        assert!(!watcher.poll(20).should_refresh);

        // Stop halts watcher and clears pending refresh.
        fs::write(&lock, r#"{"lockfileVersion":3,"v":99}"#).unwrap();
        let _ = watcher.poll(21);
        watcher.stop();
        assert!(!watcher.is_active());
        assert!(!watcher.poll(100).should_refresh);

        let _ = fs::remove_dir_all(&dir);
    }
}
