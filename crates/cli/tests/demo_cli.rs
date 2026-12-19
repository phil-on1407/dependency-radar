use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_philon-radar")
}

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/scan-cases")
}

fn load_expected() -> Value {
    let raw = fs::read_to_string(fixtures_dir().join("expected.json")).unwrap();
    serde_json::from_str(&raw).unwrap()
}

fn direct_parents_from_findings(payload: &Value, field: &str) -> Vec<String> {
    let mut set = BTreeSet::new();
    if let Some(findings) = payload["findings"].as_array() {
        for f in findings {
            if let Some(paths) = f[field].as_array() {
                for p in paths {
                    if let Some(parent) = p["directParent"].as_str() {
                        set.insert(parent.to_string());
                    }
                }
            }
        }
    }
    set.into_iter().collect()
}

#[test]
fn demo_scan_matches_expected_json_and_exit_codes() {
    let expected = load_expected();
    for case in ["A", "B", "C", "D"] {
        let output = Command::new(bin_path())
            .args([
                "demo",
                "scan",
                "--case",
                case,
                "--format",
                "json",
                "--fixtures-dir",
                fixtures_dir().to_str().unwrap(),
            ])
            .output()
            .expect("spawn philon-radar");

        let expected_code = if case == "D" { 3 } else { 0 };
        assert_eq!(
            output.status.code(),
            Some(expected_code),
            "case {case} stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
        let parsed: Value = serde_json::from_str(&stdout).expect("valid JSON on stdout");

        assert_eq!(parsed["schemaVersion"], "1.0.0");
        assert_eq!(parsed["payload"]["scan"]["isSample"], true);

        let exp = &expected[case];
        let exp_affected: Vec<String> = exp["affectedRoutes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        let exp_unknown: Vec<String> = exp["unknownRoutes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();

        assert_eq!(
            direct_parents_from_findings(&parsed["payload"], "affectedPaths"),
            exp_affected,
            "affectedRoutes mismatch for case {case}"
        );
        assert_eq!(
            direct_parents_from_findings(&parsed["payload"], "unknownPaths"),
            exp_unknown,
            "unknownRoutes mismatch for case {case}"
        );
        assert_eq!(
            parsed["payload"]["counts"]["advisoryGroups"], exp["issues"],
            "issues count mismatch for case {case}"
        );
    }
}

#[test]
fn demo_compare_matches_expected_outcomes() {
    let expected = load_expected();
    let pairs = [
        ("A", "B", "A:B", 0),
        ("B", "C", "B:C", 0),
        ("B", "D", "B:D", 3),
    ];

    for (from, to, key, expected_code) in pairs {
        let output = Command::new(bin_path())
            .args([
                "demo",
                "compare",
                "--from",
                from,
                "--to",
                to,
                "--format",
                "json",
                "--fixtures-dir",
                fixtures_dir().to_str().unwrap(),
            ])
            .output()
            .expect("spawn philon-radar compare");

        assert_eq!(
            output.status.code(),
            Some(expected_code),
            "compare {key} stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let parsed: Value = serde_json::from_slice(&output.stdout).expect("valid JSON");
        assert_eq!(
            parsed["payload"]["overallOutcome"], expected["comparisons"][key],
            "overallOutcome mismatch for {key}"
        );
    }
}

#[test]
fn invalid_case_and_fixture_fallback_fail_cleanly_on_stderr() {
    let bad_case = Command::new(bin_path())
        .args(["demo", "scan", "--case", "Z", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(bad_case.status.code(), Some(1));
    assert!(bad_case.stdout.is_empty());
    assert!(String::from_utf8_lossy(&bad_case.stderr).contains("Invalid demo case"));

    let fallback = Command::new(bin_path())
        .args(["scan", "--path", ".", "--fixture"])
        .output()
        .unwrap();
    assert_eq!(fallback.status.code(), Some(1));
    assert!(fallback.stdout.is_empty());
    assert!(String::from_utf8_lossy(&fallback.stderr).contains("forbidden"));
}
