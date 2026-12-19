use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use philon_radar_core::{
    stable_id, Advisory, AdvisoryAffected, AdvisoryProvenance, AdvisoryRange, AdvisoryRangeEvent,
    AdvisoryReference, CoverageSummary, DependencyEdge, DependencyPath, DiagnosticIssue,
    DiagnosticLevel, EdgeConfidence, EdgeKind, EdgeTarget, EnvelopeStatus, EvidenceState, Finding,
    LocalInstallationState, LookupCoverageStatus, Occurrence, ProtocolEnvelope, QueryCoverageEntry,
    RelativeSourceLocation, ResolvedVersion, ReviewStatus, ScanCounts, ScanMetadata, ScanMode,
    ScanReport, SeverityValue, SourceClassification, SourceFreshness, SourceStatus,
    PROTOCOL_SCHEMA_VERSION,
};
use schemars::schema_for;

#[derive(schemars::JsonSchema)]
#[allow(dead_code)]
struct ProtocolV1Bundle {
    scan_envelope: ProtocolEnvelope<ScanReport>,
    comparison_envelope: ProtocolEnvelope<philon_radar_core::ComparisonReport>,
    progress_event: philon_radar_core::ProgressEvent,
    exception_record: philon_radar_core::ExceptionRecord,
}

fn build_full_scan_fixture() -> ProtocolEnvelope<ScanReport> {
    let project_key = "proj_protocol_demo".to_string();
    let mut lockfile_hashes = BTreeMap::new();
    lockfile_hashes.insert("package-lock.json".to_string(), "sha256:fixture-full".to_string());

    let occ_root = Occurrence {
        id: stable_id("occ", &[&project_key, ""]),
        relative_locator: "".to_string(),
        workspace: ".".to_string(),
        ecosystem: "npm".to_string(),
        original_name: "example-app".to_string(),
        canonical_name: "example-app".to_string(),
        version: ResolvedVersion::Exact {
            value: "0.1.0".to_string(),
        },
        source_classification: SourceClassification::LocalPath,
        target_platform: None,
        observation: None,
        is_dev: false,
        is_optional: false,
    };
    let occ_parent = Occurrence {
        id: stable_id("occ", &[&project_key, "node_modules/build-tool"]),
        relative_locator: "node_modules/build-tool".to_string(),
        workspace: ".".to_string(),
        ecosystem: "npm".to_string(),
        original_name: "build-tool".to_string(),
        canonical_name: "build-tool".to_string(),
        version: ResolvedVersion::Exact {
            value: "1.0.0".to_string(),
        },
        source_classification: SourceClassification::PrivateOrInternal,
        target_platform: None,
        observation: None,
        is_dev: true,
        is_optional: false,
    };
    let occ_leaf = Occurrence {
        id: stable_id(
            "occ",
            &[&project_key, "node_modules/build-tool/node_modules/sample-lib"],
        ),
        relative_locator: "node_modules/build-tool/node_modules/sample-lib".to_string(),
        workspace: ".".to_string(),
        ecosystem: "npm".to_string(),
        original_name: "sample-lib".to_string(),
        canonical_name: "sample-lib".to_string(),
        version: ResolvedVersion::Exact {
            value: "1.2.3".to_string(),
        },
        source_classification: SourceClassification::PublicRegistry,
        target_platform: None,
        observation: None,
        is_dev: true,
        is_optional: false,
    };

    let advisory = Advisory {
        id: "GHSA-0000-0000-0001".to_string(),
        source: "fixture".to_string(),
        aliases: vec!["CVE-2025-00001".to_string()],
        modified: Some("2025-08-12T00:00:00Z".to_string()),
        withdrawn: None,
        summary: "Synthetic protocol contract advisory record".to_string(),
        affected: vec![AdvisoryAffected {
            ecosystem: "npm".to_string(),
            package_name: "sample-lib".to_string(),
            ranges: vec![AdvisoryRange {
                range_type: "SEMVER".to_string(),
                events: vec![
                    AdvisoryRangeEvent {
                        introduced: Some("0".to_string()),
                        fixed: None,
                        last_affected: None,
                    },
                    AdvisoryRangeEvent {
                        introduced: None,
                        fixed: Some("1.2.4".to_string()),
                        last_affected: None,
                    },
                ],
            }],
        }],
        severities: vec![SeverityValue::Unavailable {
            reason: "Synthetic protocol fixture omits CVSS score".to_string(),
        }],
        references: vec![AdvisoryReference {
            ref_type: "ADVISORY".to_string(),
            url: "https://example.invalid/advisories/GHSA-0000-0000-0001".to_string(),
        }],
        provenance: AdvisoryProvenance {
            source_id: "fixture-contract".to_string(),
            revision: "contract-1".to_string(),
            is_sample: true,
            freshness: SourceFreshness::SyntheticFixture,
        },
    };

    let finding = Finding {
        id: stable_id("fnd", &[&project_key, "npm", "sample-lib", &advisory.id]),
        project_key: project_key.clone(),
        ecosystem: "npm".to_string(),
        canonical_package: "sample-lib".to_string(),
        advisory_id: advisory.id.clone(),
        aliases: advisory.aliases.clone(),
        affected_versions: vec!["1.2.3".to_string()],
        affected_occurrence_ids: vec![occ_leaf.id.clone()],
        affected_paths: vec![DependencyPath {
            route_id: stable_id("rte", &[&project_key, "build-tool", "sample-lib"]),
            direct_parent: "build-tool".to_string(),
            effective_scope: EdgeKind::Dev,
            steps: vec![
                "example-app".to_string(),
                "build-tool".to_string(),
                "sample-lib".to_string(),
            ],
            occurrence_ids: vec![occ_root.id.clone(), occ_parent.id.clone(), occ_leaf.id.clone()],
            truncated: false,
        }],
        unknown_paths: vec![],
        path_count_is_lower_bound: false,
        evidence_state: EvidenceState::Affected,
        severity: SeverityValue::Unavailable {
            reason: "Synthetic protocol fixture omits CVSS score".to_string(),
        },
        patch_candidates: vec![],
        unknowns: vec![],
        review_status: ReviewStatus::Open,
        local_installation_state: LocalInstallationState::NotChecked,
    };

    ProtocolEnvelope {
        schema_version: PROTOCOL_SCHEMA_VERSION.to_string(),
        request_id: "req_contract_full".to_string(),
        scan_id: "scan_contract_full".to_string(),
        status: EnvelopeStatus::Completed,
        coverage: CoverageSummary {
            scope_description: "npm/sample-lib".to_string(),
            denominator: 1,
            checked_count: 1,
            failed_count: 0,
            unresolved_count: 0,
            unsupported_count: 0,
            excluded_count: 1,
            stale_count: 0,
            not_requested_count: 0,
            complete: true,
            entries: vec![
                QueryCoverageEntry {
                    query_key: "npm/build-tool@1.0.0".to_string(),
                    ecosystem: "npm".to_string(),
                    package_name: "build-tool".to_string(),
                    version: Some("1.0.0".to_string()),
                    status: LookupCoverageStatus::Excluded,
                    reason: Some("Non-public package source".to_string()),
                    retryable: false,
                    last_known_evidence: None,
                },
                QueryCoverageEntry {
                    query_key: "npm/sample-lib@1.2.3".to_string(),
                    ecosystem: "npm".to_string(),
                    package_name: "sample-lib".to_string(),
                    version: Some("1.2.3".to_string()),
                    status: LookupCoverageStatus::Checked,
                    reason: None,
                    retryable: false,
                    last_known_evidence: None,
                },
            ],
            sources: vec![SourceStatus {
                source_id: "fixture-contract".to_string(),
                display_name: "Synthetic Contract Fixture".to_string(),
                revision: Some("contract-1".to_string()),
                freshness: SourceFreshness::SyntheticFixture,
                updated_at: Some("2025-08-12T00:00:00Z".to_string()),
                is_sample: true,
                note: Some("Synthetic data for protocol round-trip tests only.".to_string()),
            }],
        },
        payload: ScanReport {
            scan: ScanMetadata {
                project_key,
                project_name: "example-app".to_string(),
                scope_description: "npm/sample-lib".to_string(),
                lockfile_hashes,
                parser_version: "npm-v3/0.1.0".to_string(),
                started_at: "2025-08-12T00:00:00Z".to_string(),
                ended_at: "2025-08-12T00:00:01Z".to_string(),
                mode: ScanMode::DemoFixture,
                is_sample: true,
                canceled: false,
            },
            counts: ScanCounts {
                advisory_groups: Some(1),
                distinct_affected_versions: Some(1),
                physical_occurrences: 3,
                logical_routes: 1,
                affected_occurrences: 1,
                affected_routes: 1,
                unknown_routes: 0,
                path_count_is_lower_bound: false,
            },
            occurrences: vec![occ_root.clone(), occ_parent.clone(), occ_leaf.clone()],
            edges: vec![
                DependencyEdge {
                    parent_id: occ_root.id.clone(),
                    target: EdgeTarget::Occurrence {
                        id: occ_parent.id.clone(),
                    },
                    requested_name: "build-tool".to_string(),
                    requested_range: "1.0.0".to_string(),
                    kind: EdgeKind::Dev,
                    source_location: RelativeSourceLocation::new(
                        "package-lock.json",
                        None,
                        None,
                        Some("packages.\"\".devDependencies.build-tool".to_string()),
                    )
                    .unwrap(),
                    confidence: EdgeConfidence::Exact,
                },
                DependencyEdge {
                    parent_id: occ_parent.id.clone(),
                    target: EdgeTarget::Occurrence {
                        id: occ_leaf.id.clone(),
                    },
                    requested_name: "sample-lib".to_string(),
                    requested_range: "^1.2.3".to_string(),
                    kind: EdgeKind::Dev,
                    source_location: RelativeSourceLocation::new(
                        "package-lock.json",
                        None,
                        None,
                        Some("packages.\"node_modules/build-tool\".dependencies.sample-lib".to_string()),
                    )
                    .unwrap(),
                    confidence: EdgeConfidence::Exact,
                },
            ],
            advisories: vec![advisory],
            findings: vec![finding],
        },
        issues: vec![],
    }
}

fn build_incomplete_scan_fixture() -> ProtocolEnvelope<ScanReport> {
    let mut env = build_full_scan_fixture();
    env.request_id = "req_contract_incomplete".to_string();
    env.scan_id = "scan_contract_incomplete".to_string();
    env.status = EnvelopeStatus::Incomplete;
    env.coverage.checked_count = 0;
    env.coverage.failed_count = 1;
    env.coverage.complete = false;
    env.coverage.entries[1] = QueryCoverageEntry {
        query_key: "npm/sample-lib@1.2.4".to_string(),
        ecosystem: "npm".to_string(),
        package_name: "sample-lib".to_string(),
        version: Some("1.2.4".to_string()),
        status: LookupCoverageStatus::Failed,
        reason: Some("Lookup timed out".to_string()),
        retryable: true,
        last_known_evidence: Some("GHSA-0000-0000-0001".to_string()),
    };
    env.payload.counts.advisory_groups = None;
    env.payload.counts.distinct_affected_versions = None;
    env.payload.counts.affected_occurrences = 0;
    env.payload.counts.affected_routes = 0;
    env.payload.counts.unknown_routes = 1;

    let path = env.payload.findings[0].affected_paths.remove(0);
    env.payload.findings[0].affected_versions = vec![];
    env.payload.findings[0].affected_occurrence_ids = vec![];
    env.payload.findings[0].unknown_paths = vec![path];
    env.payload.findings[0].evidence_state = EvidenceState::Unverified;
    env.payload.findings[0].severity = SeverityValue::Unavailable {
        reason: "Upstream advisory details not returned".to_string(),
    };
    env.payload.findings[0].unknowns = vec!["Lookup failed for npm/sample-lib@1.2.4".to_string()];

    env.issues.push(DiagnosticIssue {
        code: "advisory_lookup_timeout".to_string(),
        level: DiagnosticLevel::Warning,
        message: "Lookup timed out for npm/sample-lib@1.2.4. Previous finding remains unverified."
            .to_string(),
        location: Some(
            RelativeSourceLocation::new(
                "package-lock.json",
                None,
                None,
                Some("packages.\"node_modules/build-tool/node_modules/sample-lib\"".to_string()),
            )
            .unwrap(),
        ),
        retryable: true,
    });
    env
}

fn canonical_json_value<T: serde::Serialize>(value: &T) -> serde_json::Value {
    fn sort(v: serde_json::Value) -> serde_json::Value {
        match v {
            serde_json::Value::Object(map) => {
                let mut ordered = serde_json::Map::new();
                let mut keys: Vec<_> = map.keys().cloned().collect();
                keys.sort();
                for k in keys {
                    if let Some(val) = map.get(&k) {
                        ordered.insert(k, sort(val.clone()));
                    }
                }
                serde_json::Value::Object(ordered)
            }
            serde_json::Value::Array(arr) => {
                serde_json::Value::Array(arr.into_iter().map(sort).collect())
            }
            other => other,
        }
    }
    sort(serde_json::to_value(value).expect("serialize value"))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let check_only = args.iter().any(|a| a == "--check");

    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf();

    let schema = schema_for!(ProtocolV1Bundle);
    let schema_json = format!(
        "{}\n",
        serde_json::to_string_pretty(&canonical_json_value(&schema)).expect("serialize schema")
    );
    let full_json = format!(
        "{}\n",
        serde_json::to_string_pretty(&build_full_scan_fixture()).expect("serialize full fixture")
    );
    let inc_json = format!(
        "{}\n",
        serde_json::to_string_pretty(&build_incomplete_scan_fixture())
            .expect("serialize incomplete fixture")
    );

    let targets = [
        (
            repo_root.join("packages/contracts/schemas/protocol-v1.schema.json"),
            schema_json,
        ),
        (
            repo_root.join("examples/protocol/full-scan.v1.json"),
            full_json,
        ),
        (
            repo_root.join("examples/protocol/incomplete-scan.v1.json"),
            inc_json,
        ),
    ];

    let mut drift = false;
    for (path, expected) in targets {
        if check_only {
            let actual = fs::read_to_string(&path).unwrap_or_default();
            if actual != expected {
                eprintln!("Contract drift detected at {}", path.display());
                drift = true;
            }
        } else {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("create output directory");
            }
            fs::write(&path, expected).expect("write contract artifact");
            println!("Wrote {}", path.display());
        }
    }

    if drift {
        std::process::exit(1);
    }
}
