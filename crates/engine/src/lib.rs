pub mod replacement;
pub use philon_radar_parsers::assets;
pub use philon_radar_advisory::offline;
pub mod dataset;
pub fn index_action(db:&std::path::Path,operation:&str,input:Option<&std::path::Path>,digest:Option<&str>)->Result<Vec<offline::Preview>,String>{
    let now=chrono::Utc::now().timestamp();
    let mut index=offline::Index::open(db)?;
    match operation{
        "preview"|"import"=>{
            let data=offline::bytes(input.ok_or("Select a feed first.")?)?;
            if operation=="preview"{return Ok(vec![offline::preview(&data,now)?])}
            index.import(&data,digest.ok_or("Review the SHA-256 digest before import.")?,now,offline::BUDGET,&philon_radar_local::CancellationFlag::new())?;
        }
        "clear"=>index.clear()?,
        "status"=>{},
        _=>return Err("Expected preview, import, status or clear.".into())
    }
    index.history(now)
}
pub mod feeds;
pub mod github;
pub mod monitor;
pub mod scan;

pub use dataset::{
    explain_package_paths, load_external_consent_file, ExplainReport, ExplainedOccurrence,
    OfflineDatasetLookup,
};
pub use monitor::{
    MonitorCheckOutcome, MonitorNotification, MonitorScheduler, MonitorSettings,
    DAILY_REFRESH_INTERVAL_SECS,
};
pub use scan::{compare_persisted_snapshots, project_key_for_root, run_repository_scan, RepositoryScanOptions};

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use philon_radar_core::{
    compare_scans, stable_id, Advisory, AdvisoryLookup, ComparisonReport, CoverageSummary,
    DemoCaseId, DemoModeToken, DiagnosticIssue, DiagnosticLevel, EnvelopeStatus, EvidenceState,
    Finding, FixtureCaseReader, FixtureError, FixtureTransport, LocalInstallationState, LookupKey,
    LookupResult, LookupCoverageStatus, ProtocolEnvelope, QueryCoverageEntry, ResolvedVersion,
    ReviewStatus, ScanCounts, ScanMetadata, ScanMode, ScanReport, SeverityValue,
    SourceClassification, FIXTURE_DATE_PLACEHOLDER, PROTOCOL_SCHEMA_VERSION,
};
use philon_radar_parsers::{parse_npm_v3, DEFAULT_MAX_PATHS_PER_TARGET};
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("GitHub import: {0}")]
    Github(String),
    #[error(transparent)]
    Fixture(#[from] FixtureError),
    #[error("Sample fixture fallback is forbidden for normal repository scan inputs.")]
    FixtureFallbackForbidden,
    #[error("Advisory lookup error: {0}")]
    Lookup(String),
}

fn sha256_prefixed(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    format!("sha256:{}", hex::encode(hasher.finalize()))
}

/// Runs a deterministic offline demo scan for one of the four fixture cases (A, B, C, D).
/// Never reads `expected.json`, performs zero network traffic, and executes no project code.
pub fn run_demo_scan(
    fixtures_dir: &Path,
    case_id: DemoCaseId,
    retry_key: Option<&str>,
) -> Result<ProtocolEnvelope<ScanReport>, EngineError> {
    let token = DemoModeToken::for_mode(ScanMode::DemoFixture)?;
    let data = FixtureCaseReader::load(fixtures_dir, case_id)?;
    let transport = FixtureTransport::new(token, &data);

    let project_key = format!("sample_shop_demo_{}", case_id.as_str().to_ascii_lowercase());
    let scan_id = format!("scan_demo_{}", case_id.as_str().to_ascii_lowercase());
    let request_id = format!("req_demo_{}", case_id.as_str().to_ascii_lowercase());

    let inventory = parse_npm_v3(
        &project_key,
        &data.manifest_json,
        &data.lockfile_json,
        "package-lock.json",
    );

    let mut lockfile_hashes = BTreeMap::new();
    lockfile_hashes.insert("package-lock.json".to_string(), sha256_prefixed(&data.lockfile_json));

    let mut issues: Vec<DiagnosticIssue> = inventory.issues.clone();

    // Separate public-registry packages from non-public/local entries before querying.
    let mut lookup_keys_set: BTreeSet<LookupKey> = BTreeSet::new();
    let mut coverage_entries: Vec<QueryCoverageEntry> = Vec::new();
    let mut excluded_seen: BTreeSet<String> = BTreeSet::new();

    for occ in &inventory.occurrences {
        if Some(&occ.id) == inventory.root_id.as_ref() {
            continue;
        }
        match (&occ.source_classification, &occ.version) {
            (SourceClassification::PublicRegistry, ResolvedVersion::Exact { value }) => {
                lookup_keys_set.insert(LookupKey::new(&occ.ecosystem, &occ.canonical_name, value));
            }
            (classification, ver) => {
                let ver_str = ver.exact_value().map(str::to_string);
                let key = format!(
                    "{}/{}@{}",
                    occ.ecosystem,
                    occ.canonical_name,
                    ver_str.as_deref().unwrap_or("unresolved")
                );
                if excluded_seen.insert(key.clone()) {
                    let reason = match (classification, ver) {
                        (SourceClassification::PrivateOrInternal, _) => {
                            "Non-public registry source excluded from public lookup.".to_string()
                        }
                        (SourceClassification::LocalPath, _) => {
                            "Local path entry excluded from public lookup.".to_string()
                        }
                        (SourceClassification::Git, _) => {
                            "Git dependency excluded from public lookup.".to_string()
                        }
                        (_, ResolvedVersion::Unresolved { reason, .. }) => reason.clone(),
                        _ => "Source classification unknown; excluded from public lookup."
                            .to_string(),
                    };
                    coverage_entries.push(QueryCoverageEntry {
                        query_key: key,
                        ecosystem: occ.ecosystem.clone(),
                        package_name: occ.canonical_name.clone(),
                        version: ver_str,
                        status: LookupCoverageStatus::Excluded,
                        reason: Some(reason),
                        retryable: false,
                        last_known_evidence: None,
                    });
                }
            }
        }
    }

    let lookup_keys: Vec<LookupKey> = lookup_keys_set.into_iter().collect();
    let mut query_results = transport.query_keys(&lookup_keys);

    // If caller asked to retry one specific unresolved tuple, invoke single-tuple retry explicitly.
    if let Some(target_retry) = retry_key.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(matching_key) = lookup_keys.iter().find(|k| k.formatted() == target_retry) {
            let retried = transport.retry_key(matching_key);
            query_results.insert(target_retry.to_string(), retried);
            issues.push(DiagnosticIssue {
                code: "retry_attempted".to_string(),
                level: DiagnosticLevel::Info,
                message: format!("Retried lookup for {target_retry} against synthetic fixture source."),
                location: None,
                retryable: false,
            });
        } else {
            issues.push(DiagnosticIssue {
                code: "retry_key_not_found".to_string(),
                level: DiagnosticLevel::Warning,
                message: format!("Requested retry key '{target_retry}' is not part of this scan."),
                location: None,
                retryable: false,
            });
        }
    }

    let mut checked_count: u64 = 0;
    let mut failed_count: u64 = 0;
    let mut excluded_count: u64 = coverage_entries.len() as u64;

    let mut advisories_map: BTreeMap<String, Advisory> = BTreeMap::new();
    // Group hits by (ecosystem, canonical_name, advisory_id) -> Vec<occurrence_id>
    let mut affected_by_group: BTreeMap<(String, String, String), Vec<String>> = BTreeMap::new();
    // Track failed lookups by (ecosystem, canonical_name) -> (Vec<occurrence_id>, Vec<String> reasons)
    let mut failed_by_pkg: BTreeMap<(String, String), (BTreeSet<String>, Vec<String>)> =
        BTreeMap::new();

    for key in &lookup_keys {
        let formatted = key.formatted();
        let outcome = query_results
            .get(&formatted)
            .cloned()
            .unwrap_or_else(|| LookupResult::Failed {
                reason: format!("Missing transport response for {formatted}"),
                retryable: true,
            });

        match outcome {
            LookupResult::Ok { advisory_ids } => {
                checked_count += 1;
                coverage_entries.push(QueryCoverageEntry {
                    query_key: formatted,
                    ecosystem: key.ecosystem.clone(),
                    package_name: key.canonical_name.clone(),
                    version: Some(key.exact_version.clone()),
                    status: LookupCoverageStatus::Checked,
                    reason: None,
                    retryable: false,
                    last_known_evidence: None,
                });

                for adv_id in advisory_ids {
                    if let Ok(adv) = transport.fetch_advisory(&adv_id) {
                        advisories_map.entry(adv_id.clone()).or_insert(adv);
                    }
                    for occ in &inventory.occurrences {
                        if occ.ecosystem == key.ecosystem
                            && occ.canonical_name == key.canonical_name
                            && occ.version.exact_value() == Some(key.exact_version.as_str())
                        {
                            affected_by_group
                                .entry((
                                    key.ecosystem.clone(),
                                    key.canonical_name.clone(),
                                    adv_id.clone(),
                                ))
                                .or_default()
                                .push(occ.id.clone());
                        }
                    }
                }
            }
            LookupResult::Partial { reason, retryable, .. } | LookupResult::Failed { reason, retryable } => {
                failed_count += 1;
                coverage_entries.push(QueryCoverageEntry {
                    query_key: formatted.clone(),
                    ecosystem: key.ecosystem.clone(),
                    package_name: key.canonical_name.clone(),
                    version: Some(key.exact_version.clone()),
                    status: LookupCoverageStatus::Failed,
                    reason: Some(reason.clone()),
                    retryable,
                    last_known_evidence: None,
                });
                issues.push(DiagnosticIssue {
                    code: "advisory_lookup_timeout".to_string(),
                    level: DiagnosticLevel::Warning,
                    message: format!(
                        "{reason}. Affected routes remain unverified until the lookup succeeds."
                    ),
                    location: None,
                    retryable,
                });

                let entry = failed_by_pkg
                    .entry((key.ecosystem.clone(), key.canonical_name.clone()))
                    .or_default();
                entry.1.push(reason);
                for occ in &inventory.occurrences {
                    if occ.ecosystem == key.ecosystem
                        && occ.canonical_name == key.canonical_name
                        && occ.version.exact_value() == Some(key.exact_version.as_str())
                    {
                        entry.0.insert(occ.id.clone());
                    }
                }
            }
            LookupResult::OutOfScope { reason } => {
                excluded_count += 1;
                coverage_entries.push(QueryCoverageEntry {
                    query_key: formatted,
                    ecosystem: key.ecosystem.clone(),
                    package_name: key.canonical_name.clone(),
                    version: Some(key.exact_version.clone()),
                    status: LookupCoverageStatus::Excluded,
                    reason: Some(reason),
                    retryable: false,
                    last_known_evidence: None,
                });
            }
        }
    }

    coverage_entries.sort_by(|a, b| a.query_key.cmp(&b.query_key));

    let complete = failed_count == 0;
    let denominator = checked_count + failed_count;

    let mut findings: Vec<Finding> = Vec::new();
    let mut path_count_is_lower_bound = false;
    let mut affected_occurrence_ids_total: BTreeSet<String> = BTreeSet::new();
    let mut affected_versions_total = BTreeSet::new();
    let mut affected_routes_total: BTreeSet<String> = BTreeSet::new();
    let mut unknown_routes_total: BTreeSet<String> = BTreeSet::new();

    for ((ecosystem, canonical_package, advisory_id), mut occ_ids) in affected_by_group {
        occ_ids.sort();
        occ_ids.dedup();
        let mut versions = BTreeSet::new();
        let mut paths = Vec::new();
        for occ_id in &occ_ids {
            affected_occurrence_ids_total.insert(occ_id.clone());
            if let Some(occ) = inventory.occurrence_by_id(occ_id) {
                if let Some(v) = occ.version.exact_value() {
                    versions.insert(v.to_string());
                    affected_versions_total.insert((ecosystem.clone(), canonical_package.clone(), v.to_string()));
                }
            }
            let (mut p, trunc) =
                inventory.paths_to_occurrence(occ_id, DEFAULT_MAX_PATHS_PER_TARGET);
            if trunc {
                path_count_is_lower_bound = true;
            }
            for route in &p {
                affected_routes_total.insert(route.route_id.clone());
            }
            paths.append(&mut p);
        }
        paths.sort_by(|a, b| a.direct_parent.cmp(&b.direct_parent).then_with(|| a.route_id.cmp(&b.route_id)));

        let adv = advisories_map.get(&advisory_id);
        let aliases = adv.map(|a| a.aliases.clone()).unwrap_or_default();
        let severity = adv
            .and_then(|a| a.severities.first().cloned())
            .unwrap_or(SeverityValue::Unavailable {
                reason: "Upstream advisory omits severity score.".to_string(),
            });

        findings.push(Finding {
            id: stable_id(
                "fnd",
                &[&project_key, &ecosystem, &canonical_package, &advisory_id],
            ),
            project_key: project_key.clone(),
            ecosystem,
            canonical_package,
            advisory_id,
            aliases,
            affected_versions: versions.into_iter().collect(),
            affected_occurrence_ids: occ_ids,
            affected_paths: paths,
            unknown_paths: vec![],
            path_count_is_lower_bound,
            evidence_state: EvidenceState::Affected,
            severity,
            patch_candidates: vec![],
            unknowns: vec![],
            review_status: ReviewStatus::Open,
            local_installation_state: LocalInstallationState::NotChecked,
        });
    }

    for ((ecosystem, canonical_package), (occ_ids, reasons)) in failed_by_pkg {
        let mut unknown_paths = Vec::new();
        for occ_id in &occ_ids {
            let (mut p, trunc) =
                inventory.paths_to_occurrence(occ_id, DEFAULT_MAX_PATHS_PER_TARGET);
            if trunc {
                path_count_is_lower_bound = true;
            }
            for route in &p {
                unknown_routes_total.insert(route.route_id.clone());
            }
            unknown_paths.append(&mut p);
        }
        unknown_paths.sort_by(|a, b| {
            a.direct_parent
                .cmp(&b.direct_parent)
                .then_with(|| a.route_id.cmp(&b.route_id))
        });

        findings.push(Finding {
            id: stable_id(
                "fnd",
                &[&project_key, &ecosystem, &canonical_package, "unverified"],
            ),
            project_key: project_key.clone(),
            ecosystem,
            canonical_package,
            advisory_id: "unverified-lookup".to_string(),
            aliases: vec![],
            affected_versions: vec![],
            affected_occurrence_ids: vec![],
            affected_paths: vec![],
            unknown_paths,
            path_count_is_lower_bound,
            evidence_state: EvidenceState::Unverified,
            severity: SeverityValue::Unavailable {
                reason: "Lookup failed; severity cannot be evaluated.".to_string(),
            },
            patch_candidates: vec![],
            unknowns: reasons,
            review_status: ReviewStatus::Open,
            local_installation_state: LocalInstallationState::NotChecked,
        });
    }

    let (logical_routes, routes_lower_bound) = inventory.count_logical_routes(10_000);
    if routes_lower_bound {
        path_count_is_lower_bound = true;
    }

    let advisory_groups = if complete {
        Some(
            findings
                .iter()
                .filter(|f| f.evidence_state == EvidenceState::Affected)
                .count() as u64,
        )
    } else {
        None
    };

    let distinct_affected_versions = if complete {
        Some(affected_versions_total.len() as u64)
    } else {
        None
    };

    let coverage = CoverageSummary {
        scope_description: data.source.scope.join(", "),
        denominator,
        checked_count,
        failed_count,
        unresolved_count: 0,
        unsupported_count: 0,
        excluded_count,
        stale_count: 0,
        not_requested_count: 0,
        complete,
        entries: coverage_entries,
        sources: vec![transport.source_status()],
    };

    let status = if complete {
        EnvelopeStatus::Completed
    } else {
        EnvelopeStatus::Incomplete
    };

    let report = ScanReport {
        scan: ScanMetadata {
            project_key,
            project_name: inventory.project_name,
            scope_description: data.source.scope.join(", "),
            lockfile_hashes,
            parser_version: inventory.parser_version,
            started_at: FIXTURE_DATE_PLACEHOLDER.to_string(),
            ended_at: FIXTURE_DATE_PLACEHOLDER.to_string(),
            mode: ScanMode::DemoFixture,
            is_sample: true,
            canceled: false,
        },
        counts: ScanCounts {
            advisory_groups,
            distinct_affected_versions,
            physical_occurrences: inventory.occurrences.len() as u64,
            logical_routes,
            affected_occurrences: affected_occurrence_ids_total.len() as u64,
            affected_routes: affected_routes_total.len() as u64,
            unknown_routes: unknown_routes_total.len() as u64,
            path_count_is_lower_bound,
        },
        occurrences: inventory.occurrences,
        edges: inventory.edges,
        advisories: advisories_map.into_values().collect(),
        findings,
    };

    Ok(ProtocolEnvelope {
        schema_version: PROTOCOL_SCHEMA_VERSION.to_string(),
        request_id,
        scan_id,
        status,
        coverage,
        payload: report,
        issues,
    })
}

/// Runs two demo fixture scans and compares them using the shared core comparison logic.
pub fn run_demo_compare(
    fixtures_dir: &Path,
    from_case: DemoCaseId,
    to_case: DemoCaseId,
) -> Result<ProtocolEnvelope<ComparisonReport>, EngineError> {
    let baseline = run_demo_scan(fixtures_dir, from_case, None)?;
    let target = run_demo_scan(fixtures_dir, to_case, None)?;

    let comparison = compare_scans(
        &baseline.scan_id,
        &baseline.payload,
        &baseline.coverage,
        &target.scan_id,
        &target.payload,
        &target.coverage,
        from_case.as_str(),
        to_case.as_str(),
    );

    let status = if target.coverage.complete {
        EnvelopeStatus::Completed
    } else {
        EnvelopeStatus::Incomplete
    };

    let mut issues = target.issues;
    issues.retain(|i| i.level != DiagnosticLevel::Info);

    Ok(ProtocolEnvelope {
        schema_version: PROTOCOL_SCHEMA_VERSION.to_string(),
        request_id: format!(
            "req_demo_compare_{}_{}",
            from_case.as_str().to_ascii_lowercase(),
            to_case.as_str().to_ascii_lowercase()
        ),
        scan_id: target.scan_id,
        status,
        coverage: target.coverage,
        payload: comparison,
        issues,
    })
}

/// Explicit guard used by non-demo commands to prove fixture fallback is disallowed.
pub fn reject_normal_scan_fixture_fallback(use_fixture: bool) -> Result<(), EngineError> {
    if use_fixture {
        Err(EngineError::FixtureFallbackForbidden)
    } else {
        Ok(())
    }
}
pub mod portfolio;
pub mod live;
