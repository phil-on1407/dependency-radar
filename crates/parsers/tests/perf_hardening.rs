use std::collections::BTreeMap;
use std::time::Instant;

use philon_radar_core::graph::build_why_installed_graph;
use philon_radar_core::model::{ScanCounts, ScanMetadata, ScanMode, ScanReport};
use philon_radar_core::tree::build_dependency_tree;
use philon_radar_parsers::parse_npm_lockfile;
use serde_json::{json, Map, Value};

const NODE_COUNT: usize = 5_000;
#[cfg(not(debug_assertions))]
const SAMPLES: usize = 10;
#[cfg(debug_assertions)]
const SAMPLES: usize = 1;

fn percentile_ms(samples: &mut [f64], pct: f64) -> f64 {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let idx = ((samples.len() - 1) as f64 * pct).round() as usize;
    samples[idx.min(samples.len() - 1)]
}

fn generate_wide_lockfile(count: usize) -> String {
    let mut pkgs = Map::new();
    let mut root_deps = Map::new();
    for i in 0..count {
        let name = format!("pkg-wide-{i}");
        root_deps.insert(name.clone(), Value::String("1.0.0".to_string()));
        pkgs.insert(
            format!("node_modules/{name}"),
            json!({ "version": "1.0.0" }),
        );
    }
    pkgs.insert(
        String::new(),
        json!({
            "name": "bench-wide",
            "version": "1.0.0",
            "dependencies": root_deps
        }),
    );
    serde_json::to_string(&json!({
        "name": "bench-wide",
        "lockfileVersion": 3,
        "requires": true,
        "packages": pkgs
    }))
    .expect("serialize wide lockfile")
}

fn generate_deep_lockfile(count: usize) -> String {
    let mut pkgs = Map::new();
    let mut root_deps = Map::new();
    let chains = 25;
    let depth = count / chains;
    for c in 0..chains {
        let head = format!("pkg-deep-{c}-0");
        root_deps.insert(head, Value::String("1.0.0".to_string()));
        for d in 0..depth {
            let name = format!("pkg-deep-{c}-{d}");
            let mut deps = Map::new();
            if d + 1 < depth {
                deps.insert(
                    format!("pkg-deep-{c}-{}", d + 1),
                    Value::String("1.0.0".to_string()),
                );
            } else {
                deps.insert("shared-leaf".to_string(), Value::String("2.0.0".to_string()));
            }
            pkgs.insert(
                format!("node_modules/{name}"),
                json!({ "version": "1.0.0", "dependencies": deps }),
            );
        }
    }
    pkgs.insert(
        "node_modules/shared-leaf".to_string(),
        json!({ "version": "2.0.0" }),
    );
    pkgs.insert(
        String::new(),
        json!({
            "name": "bench-deep",
            "version": "1.0.0",
            "dependencies": root_deps
        }),
    );
    serde_json::to_string(&json!({
        "name": "bench-deep",
        "lockfileVersion": 3,
        "requires": true,
        "packages": pkgs
    }))
    .expect("serialize deep lockfile")
}

fn generate_cyclic_lockfile(count: usize) -> String {
    let mut pkgs = Map::new();
    let mut root_deps = Map::new();
    let groups = count / 5;
    for g in 0..groups {
        root_deps.insert(format!("cyc-{g}-0"), Value::String("1.0.0".to_string()));
        for m in 0..5 {
            let name = format!("cyc-{g}-{m}");
            let next = format!("cyc-{g}-{}", (m + 1) % 5);
            let mut deps = Map::new();
            deps.insert(next, Value::String("1.0.0".to_string()));
            if m == 2 {
                deps.insert("cyc-hub".to_string(), Value::String("1.0.0".to_string()));
            }
            pkgs.insert(
                format!("node_modules/{name}"),
                json!({ "version": "1.0.0", "dependencies": deps }),
            );
        }
    }
    pkgs.insert(
        "node_modules/cyc-hub".to_string(),
        json!({
            "version": "1.0.0",
            "dependencies": { "cyc-0-0": "1.0.0" }
        }),
    );
    pkgs.insert(
        String::new(),
        json!({
            "name": "bench-cyclic",
            "version": "1.0.0",
            "dependencies": root_deps
        }),
    );
    serde_json::to_string(&json!({
        "name": "bench-cyclic",
        "lockfileVersion": 3,
        "requires": true,
        "packages": pkgs
    }))
    .expect("serialize cyclic lockfile")
}

fn report_from_inventory(name: &str, inv: philon_radar_parsers::ParsedInventory) -> ScanReport {
    let occ_count = inv.occurrences.len() as u64;
    ScanReport {
        scan: ScanMetadata {
            project_key: format!("bench-{name}"),
            project_name: format!("bench-{name}"),
            scope_description: "Synthetic benchmark lockfile".to_string(),
            lockfile_hashes: BTreeMap::new(),
            parser_version: inv.parser_version,
            started_at: "2026-12-19T00:00:00Z".to_string(),
            ended_at: "2026-12-19T00:00:00Z".to_string(),
            mode: ScanMode::LocalOnly,
            is_sample: false,
            canceled: false,
        },
        counts: ScanCounts {
            advisory_groups: None,
            distinct_affected_versions: None,
            physical_occurrences: occ_count,
            logical_routes: inv.edges.len() as u64,
            affected_occurrences: 0,
            affected_routes: 0,
            unknown_routes: 0,
            path_count_is_lower_bound: false,
        },
        occurrences: inv.occurrences,
        edges: inv.edges,
        advisories: vec![],
        findings: vec![],
    }
}

fn run_topology(label: &str, lockfile: &str, target_hint: &str) {
    let mut parse_ms = Vec::with_capacity(SAMPLES);
    let mut tree_ms = Vec::with_capacity(SAMPLES);
    let mut graph_ms = Vec::with_capacity(SAMPLES);
    let mut combined_ms = Vec::with_capacity(SAMPLES);
    let mut occ_total = 0usize;
    let mut edge_total = 0usize;
    let mut tree_returned = 0usize;
    let mut graph_paths = 0usize;

    for _ in 0..SAMPLES {
        let t0 = Instant::now();
        let inv = parse_npm_lockfile(label, None, Some(lockfile), "package-lock.json");
        let t_parse = t0.elapsed().as_secs_f64() * 1000.0;

        occ_total = inv.occurrences.len();
        edge_total = inv.edges.len();
        let target_id = inv
            .occurrences
            .iter()
            .find(|o| o.canonical_name == target_hint)
            .map(|o| o.id.clone())
            .unwrap_or_else(|| inv.occurrences[1].id.clone());
        let report = report_from_inventory(label, inv);

        let t1 = Instant::now();
        let tree = build_dependency_tree(&report, NODE_COUNT);
        let t_tree = t1.elapsed().as_secs_f64() * 1000.0;
        tree_returned = tree.returned_count;

        let t2 = Instant::now();
        let graph = build_why_installed_graph(&report, &target_id, 6, 120);
        let t_graph = t2.elapsed().as_secs_f64() * 1000.0;
        graph_paths = graph.returned_paths;

        parse_ms.push(t_parse);
        tree_ms.push(t_tree);
        graph_ms.push(t_graph);
        combined_ms.push(t_parse + t_tree + t_graph);
    }

    let parse_p50 = percentile_ms(&mut parse_ms.clone(), 0.50);
    let parse_p95 = percentile_ms(&mut parse_ms, 0.95);
    let tree_p50 = percentile_ms(&mut tree_ms.clone(), 0.50);
    let tree_p95 = percentile_ms(&mut tree_ms, 0.95);
    let graph_p50 = percentile_ms(&mut graph_ms.clone(), 0.50);
    let graph_p95 = percentile_ms(&mut graph_ms, 0.95);
    let total_p50 = percentile_ms(&mut combined_ms.clone(), 0.50);
    let total_p95 = percentile_ms(&mut combined_ms, 0.95);

    eprintln!(
        "BENCH topology={label} bytes={} occ={occ_total} edges={edge_total} tree_nodes={tree_returned} graph_paths={graph_paths} parse_p50={parse_p50:.2}ms parse_p95={parse_p95:.2}ms tree_p50={tree_p50:.2}ms tree_p95={tree_p95:.2}ms graph_p50={graph_p50:.2}ms graph_p95={graph_p95:.2}ms total_p50={total_p50:.2}ms total_p95={total_p95:.2}ms",
        lockfile.len()
    );

    assert!(occ_total >= NODE_COUNT, "expected >= {NODE_COUNT} occurrences, got {occ_total}");
    #[cfg(not(debug_assertions))]
    assert!(
        total_p95 < 3_000.0,
        "combined parse+tree+graph p95 ({total_p95:.2}ms) exceeded 3000ms target on {label}"
    );
}

#[test]
fn benchmark_5000_node_topologies() {
    let wide = generate_wide_lockfile(NODE_COUNT);
    let deep = generate_deep_lockfile(NODE_COUNT);
    let cyclic = generate_cyclic_lockfile(NODE_COUNT);

    run_topology("wide", &wide, "pkg-wide-2500");
    run_topology("deep", &deep, "shared-leaf");
    run_topology("cyclic", &cyclic, "cyc-hub");
}

#[test]
fn malformed_and_untrusted_inputs_fail_safely_without_panic() {
    // 1. Truncated JSON
    let truncated = parse_npm_lockfile("bad", None, Some("{ \"lockfileVersion\": 3, \"packages\": {"), "package-lock.json");
    assert!(!truncated.issues.is_empty());

    // 2. Path traversal in lockfile path
    let escape = parse_npm_lockfile("bad", None, Some("{}"), "../outside/package-lock.json");
    assert!(escape.issues.iter().any(|i| i.code == "invalid_lockfile_path"));

    // 3. Absolute lockfile path
    let abs = parse_npm_lockfile("bad", None, Some("{}"), "/etc/passwd");
    assert!(abs.issues.iter().any(|i| i.code == "invalid_lockfile_path"));

    // 4. Wrong field types
    let wrong_types = parse_npm_lockfile(
        "bad",
        None,
        Some(r#"{"lockfileVersion": "not-a-number", "packages": []}"#),
        "package-lock.json",
    );
    assert!(!wrong_types.issues.is_empty());

    // 5. Hostile package name characters preserved as untrusted data (no panic/exec)
    let hostile_lock = json!({
        "name": "hostile-<script>alert(1)</script>",
        "lockfileVersion": 3,
        "packages": {
            "": { "name": "root", "dependencies": { "$(rm -rf /)": "1.0.0" } },
            "node_modules/$(rm -rf /)": { "version": "1.0.0" },
            "node_modules/ctrl-\u{0007}-pkg": { "version": "1.0.0" }
        }
    })
    .to_string();
    let hostile = parse_npm_lockfile("hostile", None, Some(&hostile_lock), "package-lock.json");
    assert!(!hostile.occurrences.is_empty());
    let report = report_from_inventory("hostile", hostile);
    let tree = build_dependency_tree(&report, 100);
    assert!(tree.returned_count >= 1);
}
