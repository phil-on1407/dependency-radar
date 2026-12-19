use std::path::PathBuf;
use std::process::Command;

use philon_radar_desktop_lib::{demo_compare, demo_scan};
use serde_json::Value;

fn cli_bin() -> PathBuf {
    // Workspace target/debug/philon-radar binary built alongside desktop tests.
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/debug/philon-radar");
    if cfg!(windows) {
        path.set_extension("exe");
    }
    path
}

fn ensure_cli_binary() -> PathBuf {
    let bin = cli_bin();
    if !bin.exists() {
        let status = Command::new("cargo")
            .args(["build", "--offline", "-p", "philon-radar-cli"])
            .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
            .status()
            .expect("build philon-radar-cli");
        assert!(status.success(), "philon-radar-cli build failed");
    }
    bin
}

#[test]
fn desktop_commands_match_cli_normalized_json_for_all_demo_cases() {
    let bin = ensure_cli_binary();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/scan-cases");

    for case in ["A", "B", "C", "D"] {
        let desktop_env = demo_scan(case.to_string(), None).expect("desktop demo_scan");
        let desktop_val: Value = serde_json::to_value(&desktop_env).unwrap();

        let output = Command::new(&bin)
            .args([
                "demo",
                "scan",
                "--case",
                case,
                "--format",
                "json",
                "--fixtures-dir",
                fixtures.to_str().unwrap(),
            ])
            .output()
            .expect("run philon-radar demo scan");

        let expected_code = if case == "D" { 3 } else { 0 };
        assert_eq!(output.status.code(), Some(expected_code));
        let cli_val: Value = serde_json::from_slice(&output.stdout).expect("valid CLI JSON");
        assert_eq!(desktop_val, cli_val, "CLI/desktop parity mismatch for case {case}");
    }

    for (from, to, code) in [("A", "B", 0), ("B", "C", 0), ("B", "D", 3)] {
        let desktop_cmp =
            demo_compare(from.to_string(), to.to_string()).expect("desktop demo_compare");
        let desktop_val: Value = serde_json::to_value(&desktop_cmp).unwrap();

        let output = Command::new(&bin)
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
                fixtures.to_str().unwrap(),
            ])
            .output()
            .expect("run philon-radar demo compare");

        assert_eq!(output.status.code(), Some(code));
        let cli_val: Value = serde_json::from_slice(&output.stdout).expect("valid CLI compare JSON");
        assert_eq!(
            desktop_val, cli_val,
            "CLI/desktop parity mismatch for compare {from}->{to}"
        );
    }
}
