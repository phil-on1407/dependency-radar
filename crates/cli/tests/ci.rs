use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};
#[test]
fn sarif_policy_exits_and_redaction() {
    let tmp = std::env::temp_dir().join(format!("dr-policy-{}", std::process::id()));
    fs::create_dir_all(&tmp).unwrap();
    let scan = tmp.join("scan.json");
    let policy = tmp.join("policy.json");
    let base = tmp.join("base.json");
    let mut doc: Value =
        serde_json::from_str(include_str!("../../../examples/protocol/full-scan.v1.json")).unwrap();
    doc["payload"]["findings"][0]["severity"] =
        json!({"state":"known","scheme":"CVSS","score":8.0});
    let run = |d: &Value, p: Value, b: Option<&Path>, expected: i32| {
        fs::write(&scan, d.to_string()).unwrap();
        fs::write(&policy, p.to_string()).unwrap();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_philon-radar"));
        cmd.args(["ci", "--input"])
            .arg(&scan)
            .arg("--policy")
            .arg(&policy);
        if let Some(v) = b {
            cmd.arg("--baseline").arg(v);
        }
        let out = cmd.output().unwrap();
        assert_eq!(
            out.status.code(),
            Some(expected),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!String::from_utf8_lossy(&out.stdout).contains("CANARY"));
    };
    let p = json!({"minimumScore":7.0,"newOnly":false});
    run(&doc, p.clone(), None, 2);
    let new = json!({"minimumScore":7.0,"newOnly":true});
    fs::write(&base, doc.to_string()).unwrap();
    run(&doc, new.clone(), Some(&base), 0);
    let mut drift = doc.clone();
    drift["payload"]["scan"]["projectKey"] = "other".into();
    fs::write(&base, drift.to_string()).unwrap();
    run(&doc, new, Some(&base), 1);
    let mut ex = json!({"minimumScore":7.0,"newOnly":false,"exceptions":[{"advisoryId":"GHSA-0000-0000-0001","ecosystem":"npm","package":"sample-lib","version":"1.2.3","workspace":".","projectKey":"proj_protocol_demo","owner":"CANARY","reason":"reviewed","expires":"2001-01-01T00:00:00Z"}]});
    run(&doc, ex.clone(), None, 2);
    ex["exceptions"][0]["expires"] = "2099-01-01T00:00:00Z".into();
    run(&doc, ex, None, 0);
    doc["coverage"]["complete"] = false.into();
    run(&doc, p.clone(), None, 3);
    doc["coverage"]["complete"] = true.into();
    doc["payload"]["findings"] = json!([]);
    run(&doc, p.clone(), None, 0);
    doc["status"] = "canceled".into();
    run(&doc, p, None, 130);
    fs::remove_dir_all(tmp).unwrap();
}
