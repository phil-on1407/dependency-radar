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
fn scanning_with_a_missing_external_index_does_not_create_a_database() {
    let repo = TempDir::new("readonly");
    repo.write("package-lock.json", include_str!("../../../fixtures/npm/v2-no-double-count/package-lock.json"));
    let ext = TempDir::new("missing_index");
    let db = ext.0.join("missing.sqlite3");
    for path in [&db, &repo.0.join("internal.sqlite3")] {
        let result = Command::new(bin_path()).args(["scan","--path"]).arg(&repo.0)
            .args(["--mode","offline-index","--index"]).arg(path).output().unwrap();
        assert_eq!(result.status.code(),Some(1));
        assert!(!path.exists());
    }
}

#[test]
fn mixed_offline_feeds_keep_independent_matches_and_freshness() {
    let repo = TempDir::new("mixed");
    repo.write("package-lock.json", include_str!("../../../fixtures/npm/v2-no-double-count/package-lock.json"));
    repo.write("Gemfile.lock", "GEM\n  remote: https://rubygems.org/\n  specs:\n    mini-util (1.2.3)\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  mini-util\n");
    let ext = TempDir::new("feeds");
    let db = ext.0.join("index.sqlite3");
    let import = |ecosystem: &str, id: &str, age: i64| {
        let generated = (chrono::Utc::now() - chrono::Duration::days(age)).to_rfc3339();
        let feed = serde_json::json!({
            "source":"OSV", "ecosystem":ecosystem, "generated":generated,
            "license":"Synthetic", "complete":true, "records":[{
                "id":id, "modified":generated,
                "affected":[{"package":{"ecosystem":ecosystem,"name":"mini-util"},"versions":["1.2.3"]}]
            }]
        });
        let path = ext.write("feed.json", &feed.to_string());
        let digest = philon_radar_engine::index_action(&db, "preview", Some(&path), None).unwrap().remove(0).sha256;
        let output = Command::new(bin_path()).args(["index", "import", "--db"]).arg(&db)
            .arg("--input").arg(path).args(["--sha256", &digest]).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        digest
    };
    let scan = |code: i32| {
        let output = Command::new(bin_path()).args(["scan", "--path"]).arg(&repo.0)
            .args(["--mode", "offline-index", "--index"]).arg(&db).args(["--format", "json"]).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{}", String::from_utf8_lossy(&output.stderr));
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let npm = import("npm", "GHSA-0000-0000-0001", 0);
    let missing = scan(3);
    assert_eq!(missing["coverage"]["checkedCount"], 1);
    assert_eq!(missing["coverage"]["failedCount"], 1);
    assert_eq!(missing["coverage"]["staleCount"], 0);
    assert!(missing["coverage"]["sources"].as_array().unwrap().iter()
        .any(|s| s["sourceId"]=="offline-osv/RubyGems" && s["freshness"]=="unavailable"));
    let ruby = import("RubyGems", "GHSA-0000-0000-0002", 0);
    let both = scan(0);
    assert_eq!(both["coverage"]["checkedCount"], 2);
    assert_eq!(both["payload"]["counts"]["advisoryGroups"], 2);
    let sources = both["coverage"]["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 2);
    for (eco, digest, id) in [("npm", npm, "GHSA-0000-0000-0001"), ("RubyGems", ruby, "GHSA-0000-0000-0002")] {
        assert!(sources.iter().any(|s| s["sourceId"] == format!("offline-osv/{eco}") && s["revision"] == digest));
        assert!(both["payload"]["findings"].as_array().unwrap().iter()
            .any(|f| f["ecosystem"] == eco && f["advisoryId"] == id));
    }
    import("npm", "GHSA-0000-0000-0003", 8);
    let partial = scan(3);
    assert_eq!(partial["coverage"]["denominator"], 2);
    assert_eq!(partial["coverage"]["checkedCount"], 1);
    assert_eq!(partial["coverage"]["failedCount"], 1);
    assert_eq!(partial["coverage"]["staleCount"], 1);
    assert_eq!(partial["coverage"]["entries"].as_array().unwrap().iter().filter(|e| e["status"]=="stale").count(), 1);
    assert_eq!(partial["payload"]["findings"][0]["ecosystem"], "RubyGems");
    assert!(partial["payload"]["counts"]["advisoryGroups"].is_null());
    let human = Command::new(bin_path()).args(["scan", "--path"]).arg(&repo.0)
        .args(["--mode", "offline-index", "--index"]).arg(&db).args(["--format", "human"]).output().unwrap();
    let text = String::from_utf8(human.stdout).unwrap();
    assert!(text.contains("Offline OSV · RubyGems · Fresh") && text.contains("Offline OSV · npm · Stale"));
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
    let preview=Command::new(bin_path()).args(["consent-preview","--path",repo.0.to_str().unwrap()]).output().unwrap();
    let mut policy:Value=serde_json::from_slice(&preview.stdout).unwrap();
    assert_eq!(policy["approvedKeys"],serde_json::json!(["npm/pub-lib@1.0.0"]));
    assert_eq!(policy["revoked"],true);
    let online=|policy:&Value|{
        let file=ext.write("reviewed.json",&policy.to_string());
        Command::new(bin_path()).args(["scan","--path",repo.0.to_str().unwrap(),"--mode","online","--consent-file",file.to_str().unwrap()]).output().unwrap()
    };
    assert_eq!(online(&policy).status.code(),Some(3));
    policy["projectKey"]="different".into();
    assert_eq!(online(&policy).status.code(),Some(1));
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

#[test]
fn pnpm_and_npm_share_discovery_scan_and_explain_even_with_partial_coverage() {
    let repo = TempDir::new("mixed-pnpm");
    let lock = include_str!("../../../fixtures/pnpm/pnpm-lock.yaml");
    repo.write("web/pnpm-lock.yaml", lock);
    repo.write("web/apps/a/package.json", r#"{"dependencies":{"widget":"^2"}}"#);
    repo.write("package-lock.json", r#"{"lockfileVersion":3,"packages":{"":{"dependencies":{"other":"1"}},"node_modules/other":{"version":"1.0.0"}}}"#);
    let run = |cmd: &str, args: &[&str], code| {
        let out = Command::new(bin_path()).arg(cmd).arg("--path").arg(&repo.0)
            .args(["--format", "json"]).args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(code), "{:?}", out.stderr);
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let scan = run("scan", &["--mode", "local-only"], 0);
    assert!(scan["payload"]["scan"]["lockfileHashes"]["web/pnpm-lock.yaml"].is_string());
    assert_eq!(scan["issues"], serde_json::json!([]));
    assert_eq!(scan["coverage"]["notRequestedCount"], 6);
    for (name, copies, routes) in [("other", 1, 1), ("shared", 1, 2), ("@demo/widget", 2, 2), ("widget", 1, 1)] {
        let explain = run("explain", &["--package", name], 0);
        assert_eq!(explain["physicalCopies"], copies);
        assert_eq!(explain["logicalRoutes"], routes);
    }

    repo.write("web/pnpm-lock.yaml", &lock.replace("link:../../packages/local", "link:../../missing"));
    let partial = run("scan", &[], 3);
    assert_eq!(partial["coverage"]["unresolvedCount"], 2);
    assert_eq!(partial["coverage"]["complete"], false);
    assert_eq!(partial["issues"][0]["code"], "pnpm_missing_workspace");

    repo.write("web/pnpm-lock.yaml", include_str!("../../../fixtures/pnpm/malformed.yaml"));
    let bad = run("scan", &[], 3);
    assert!(bad["issues"].as_array().unwrap().iter().any(|i| i["code"] == "pnpm_malformed_lockfile"));
    assert!(bad["payload"]["occurrences"].as_array().unwrap().iter().any(|o| o["canonicalName"] == "other"));

    repo.write("web/pnpm-lock.yaml", lock);
    repo.write("package-lock.json", "{");
    let bad_npm = run("scan", &[], 3);
    assert!(bad_npm["payload"]["occurrences"].as_array().unwrap().iter().any(|o| o["canonicalName"] == "shared"));
}

#[test]
fn packaged_demo_needs_no_checkout_and_scans_never_write_history_into_target() {
    let repo = TempDir::new("packaged");
    let sample = Command::new(bin_path()).current_dir(&repo.0)
        .args(["demo","scan","--case","B","--format","json"]).output().unwrap();
    let env: Value = serde_json::from_slice(&sample.stdout).unwrap();
    assert_eq!(env["payload"]["counts"]["affectedRoutes"],1);
    let db = repo.0.join("inside.db");
    let denied = Command::new(bin_path()).args(["scan","--path"]).arg(&repo.0)
        .arg("--db").arg(&db).output().unwrap();
    assert_eq!(denied.status.code(),Some(1));
    assert!(!db.exists());
}

#[test]
fn sbom_compares_17_locally_and_keeps_export_at_16() {
    let temp = TempDir::new("sbom");
    let input = temp.write("scan.json", include_str!("../../../examples/protocol/full-scan.v1.json"));
    let mut command = Command::new(bin_path());
    command.args(["sbom", "--artifact", "demo", "--input"]).arg(input);
    let result = command.output().unwrap();
    assert!(result.status.success());
    let mut doc: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(doc["specVersion"], "1.6");
    doc["specVersion"] = "1.7".into();
    doc["metadata"]["timestamp"] = "2026-12-01T00:00:00Z".into();
    doc["components"][0]["purl"] = "pkg:npm/sample-lib@1.2.3?source=SECRET_CANARY".into();
    let build = temp.write("build.json", &doc.to_string());
    command.arg("--build").arg(&build);
    let result = command.output().unwrap();
    assert!(result.status.success());
    assert!(result.stderr.is_empty());
    assert!(!String::from_utf8_lossy(&result.stdout).contains("SECRET_CANARY"));
    let diff: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(diff["schemaVersion"], "1.0.0");
    assert_eq!(diff["unresolved"], 1);
    assert_eq!(diff["onlyInBuild"], serde_json::json!([]));

    doc["specVersion"] = "2.0".into();
    fs::write(build, doc.to_string()).unwrap();
    let result = command.output().unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    let error = String::from_utf8(result.stderr).unwrap();
    assert!(error.contains("1.6") && error.contains("1.7"));
    assert!(!error.contains("SECRET_CANARY"));
}

#[test]
fn pylock_matches_a_reviewed_offline_feed_and_reports_missing_graph_data() {
    let repo = TempDir::new("pylock");
    let lock = include_str!("../../../fixtures/python/pylock/pylock.toml");
    repo.write("pylock.toml", lock);
    let ext = TempDir::new("pylock_feed");
    let db = ext.0.join("index.sqlite3");
    let generated = chrono::Utc::now().to_rfc3339();
    let feed = serde_json::json!({
        "source":"OSV", "ecosystem":"PyPI", "generated":generated,
        "license":"Synthetic", "complete":true, "records":[{
            "id":"GHSA-0000-0000-0003", "modified":generated,
            "affected":[{"package":{"ecosystem":"PyPI","name":"mini-util"},"versions":["1.2.3"]}]
        }]
    });
    let path = ext.write("feed.json", &feed.to_string());
    let digest = philon_radar_engine::index_action(&db, "preview", Some(&path), None).unwrap().remove(0).sha256;
    philon_radar_engine::index_action(&db, "import", Some(&path), Some(&digest)).unwrap();
    for (input, code) in [(lock.to_owned(), 0), (lock.replace("dependencies = []", ""), 3)] {
        repo.write("pylock.toml", &input);
        let output = Command::new(bin_path()).args(["scan", "--path"]).arg(&repo.0)
            .args(["--mode", "offline-index", "--index"]).arg(&db).args(["--format", "json"]).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{}", String::from_utf8_lossy(&output.stderr));
        let result: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(result["schemaVersion"], "1.0.0");
        assert_eq!(result["coverage"]["checkedCount"], 2);
        assert_eq!(result["payload"]["findings"][0]["advisoryId"], "GHSA-0000-0000-0003");
        assert_eq!(result["coverage"]["complete"], code == 0);
    }
}
