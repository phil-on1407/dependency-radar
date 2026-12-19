use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_philon-radar")
}

struct TempDir(PathBuf);
impl TempDir {
    fn new(label: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "philon_radar_prodcli_{label}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn write(&self, rel: &str, content: &str) -> PathBuf {
        let p = self.0.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&p, content).unwrap();
        p
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn scans_non_ascii_repo_with_external_consent_offline_dataset_projects_explain_and_sources() {
    let repo = TempDir::new("projet-éàü-日本語");
    repo.write("package.json", r#"{"name":"intl-app","version":"1.0.0"}"#);
    repo.write(
        "package-lock.json",
        r#"{
          "name": "intl-app",
          "lockfileVersion": 3,
          "packages": {
            "": {
              "name": "intl-app",
              "version": "1.0.0",
              "dependencies": { "pub-lib": "1.0.0", "priv-lib": "1.0.0" }
            },
            "node_modules/pub-lib": {
              "version": "1.0.0",
              "resolved": "https://registry.npmjs.org/pub-lib/-/1.0.0.tgz"
            },
            "node_modules/priv-lib": {
              "version": "1.0.0",
              "resolved": "https://corp.internal/priv-lib-1.0.0.tgz"
            }
          }
        }"#,
    );

    let ext = TempDir::new("external-config");
    let db_path = ext.0.join("radar.sqlite3");
    let consent_path = ext.write(
        "consent.json",
        r#"{
          "destination": "https://api.osv.dev",
          "approvedKeys": ["npm/pub-lib@1.0.0", "npm/priv-lib@1.0.0"],
          "revoked": false
        }"#,
    );
    let dataset_path = ext.write(
        "dataset.json",
        r#"{
          "revision": "mock-ds-1",
          "responses": {
            "npm/pub-lib@1.0.0": { "status": "ok", "ids": ["GHSA-test-0001"] },
            "npm/priv-lib@1.0.0": { "status": "ok", "ids": ["GHSA-should-never-hit"] }
          },
          "advisories": [{
            "id": "GHSA-test-0001",
            "source": "offline-dataset",
            "aliases": ["CVE-2026-0001"],
            "summary": "Offline dataset test advisory",
            "affected": [],
            "severities": [{ "state": "unavailable", "reason": "test" }],
            "references": [],
            "provenance": {
              "sourceId": "offline-dataset",
              "revision": "mock-ds-1",
              "isSample": false,
              "freshness": "fresh"
            }
          }]
        }"#,
    );

    // 1. Complete offline-index scan with findings exits 0 and excludes private package.
    let scan = Command::new(bin_path())
        .args([
            "scan",
            "--path",
            repo.0.to_str().unwrap(),
            "--mode",
            "offline-index",
            "--consent-file",
            consent_path.to_str().unwrap(),
            "--advisory-dataset",
            dataset_path.to_str().unwrap(),
            "--db",
            db_path.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(scan.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&scan.stderr));
    let parsed: Value = serde_json::from_slice(&scan.stdout).unwrap();
    assert_eq!(parsed["payload"]["counts"]["advisoryGroups"], 1);
    assert_eq!(parsed["coverage"]["checkedCount"], 1);
    assert_eq!(parsed["coverage"]["excludedCount"], 1);
    assert!(!String::from_utf8_lossy(&scan.stdout).contains("GHSA-should-never-hit"));
    assert!(!String::from_utf8_lossy(&scan.stdout).contains(repo.0.to_str().unwrap()));

    // 2. Consent file placed INSIDE target repository is rejected with exit code 1.
    let bad_consent = repo.write("consent-inside.json", r#"{"approvedKeys":[]}"#);
    let rejected = Command::new(bin_path())
        .args([
            "scan",
            "--path",
            repo.0.to_str().unwrap(),
            "--mode",
            "offline-index",
            "--consent-file",
            bad_consent.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(rejected.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("outside the scanned target"));

    // 3. Projects command lists persisted project.
    let projects = Command::new(bin_path())
        .args(["projects", "--db", db_path.to_str().unwrap(), "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(projects.status.code(), Some(0));
    let p_val: Value = serde_json::from_slice(&projects.stdout).unwrap();
    assert_eq!(p_val.as_array().unwrap().len(), 1);

    // 4. Explain traces package routes cleanly.
    let explain = Command::new(bin_path())
        .args([
            "explain",
            "--path",
            repo.0.to_str().unwrap(),
            "--package",
            "pub-lib",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(explain.status.code(), Some(0));
    let e_val: Value = serde_json::from_slice(&explain.stdout).unwrap();
    assert_eq!(e_val["physicalCopies"], 1);
    assert_eq!(e_val["logicalRoutes"], 1);

    // 5. Sources shows allowlist and default local-only mode.
    let sources = Command::new(bin_path())
        .args(["sources", "--db", db_path.to_str().unwrap(), "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(sources.status.code(), Some(0));
    let s_val: Value = serde_json::from_slice(&sources.stdout).unwrap();
    assert_eq!(s_val["defaultMode"], "local_only");

    // 6. Online mode with no dataset/consent returns incomplete exit code 3.
    let inc = Command::new(bin_path())
        .args(["scan", "--path", repo.0.to_str().unwrap(), "--mode", "online", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(inc.status.code(), Some(3));

    // 7. Plan command is strictly read-only and leaves target files byte-for-byte unchanged.
    let before_pkg = fs::read(repo.0.join("package.json")).unwrap();
    let before_lock = fs::read(repo.0.join("package-lock.json")).unwrap();
    let plan = Command::new(bin_path())
        .args([
            "plan",
            "--path",
            repo.0.to_str().unwrap(),
            "--mode",
            "local-only",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(plan.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&plan.stderr));
    let plan_val: Value = serde_json::from_slice(&plan.stdout).unwrap();
    assert!(plan_val["readOnlyGuarantee"].as_str().unwrap().contains("read-only"));
    assert_eq!(fs::read(repo.0.join("package.json")).unwrap(), before_pkg);
    assert_eq!(fs::read(repo.0.join("package-lock.json")).unwrap(), before_lock);
}
