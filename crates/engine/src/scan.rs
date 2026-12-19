use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use chrono::Utc;
use philon_radar_core::{
    authorize_outbound_keys, stable_id, Advisory, AdvisoryLookup, CoverageSummary,
    DiagnosticIssue, DiagnosticLevel, EnvelopeStatus, EvidenceState, Finding,
    LocalInstallationState, LookupCoverageStatus, LookupResult, ProjectConsentPolicy,
    ProtocolEnvelope, QueryCoverageEntry, ReviewStatus, ScanCounts, ScanMetadata, ScanMode,
    ScanReport, SeverityValue, SourceFreshness, SourceStatus, OSV_API_DESTINATION,
    PROTOCOL_SCHEMA_VERSION,
};
use philon_radar_local::{
    discover_repository, observe_installed_npm, read_bounded_file, CancellationFlag,
    DiscoveryLimits, RecognizedFormat,
};
use philon_radar_parsers::{
    parse_gemfile_lock, parse_npm_workspace_lockfiles, DEFAULT_MAX_PATHS_PER_TARGET,
};
use philon_radar_storage::Storage;
use sha2::{Digest, Sha256};

use crate::EngineError;

fn hash_str(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    format!("sha256:{}", hex::encode(hasher.finalize()))
}

pub fn project_key_for_root(root: &Path) -> Result<String, EngineError> {
    let canonical = fs::canonicalize(root)
        .map_err(|e| EngineError::Lookup(format!("Cannot access project root: {e}")))?;
    Ok(stable_id("proj", &[&canonical.to_string_lossy()]))
}

pub struct RepositoryScanOptions<'a> {
    pub root: &'a Path,
    pub mode: ScanMode,
    pub check_installed: bool,
    pub destination: &'a str,
    pub consent_policy: Option<&'a ProjectConsentPolicy>,
    pub lookup: Option<&'a dyn AdvisoryLookup>,
    pub storage: Option<&'a mut Storage>,
    pub cancel: &'a CancellationFlag,
}

/// Executes a bounded read-only repository scan across discovery, npm v2/v3 parsing,
/// optional local drift observation, strict outbound consent gating, and optional SQLite storage.
/// Demo fixture mode is strictly rejected here to keep samples isolated from real scans.
pub fn run_repository_scan(
    opts: RepositoryScanOptions<'_>,
) -> Result<ProtocolEnvelope<ScanReport>, EngineError> {
    if opts.mode == ScanMode::DemoFixture {
        return Err(EngineError::FixtureFallbackForbidden);
    }

    let started_at = Utc::now().to_rfc3339();
    let project_key = project_key_for_root(opts.root)?;
    let scan_id = stable_id("scan", &[&project_key, &started_at]);
    let request_id = stable_id("req", &[&scan_id]);

    let limits = DiscoveryLimits::default();
    let preview = discover_repository(opts.root, limits, opts.cancel)
        .map_err(|e| EngineError::Lookup(e.to_string()))?;

    let mut issues: Vec<DiagnosticIssue> = preview.issues.clone();

    if preview.canceled || opts.cancel.is_canceled() {
        let ended_at = Utc::now().to_rfc3339();
        return Ok(canceled_envelope(
            request_id,
            scan_id,
            project_key,
            preview.root_display_name,
            opts.mode,
            started_at,
            ended_at,
            issues,
        ));
    }

    // Group discovered npm manifests and lockfiles per workspace directory.
    let mut manifests_by_dir: BTreeMap<String, String> = BTreeMap::new();
    let mut lockfiles_by_dir: BTreeMap<String, String> = BTreeMap::new();
    let mut ruby_lockfiles: Vec<(String, String)> = Vec::new();
    let mut lockfile_hashes: BTreeMap<String, String> = BTreeMap::new();

    for file in &preview.supported_files {
        let dir = file
            .relative_path
            .rsplit_once('/')
            .map(|(d, _)| d.to_string())
            .unwrap_or_else(|| ".".to_string());
        let content = match read_bounded_file(opts.root, &file.relative_path, limits.max_file_bytes) {
            Ok(c) => c,
            Err(err) => {
                issues.push(DiagnosticIssue {
                    code: "read_file_failed".to_string(),
                    level: DiagnosticLevel::Warning,
                    message: format!("Skipped '{}': {err}", file.relative_path),
                    location: None,
                    retryable: false,
                });
                continue;
            }
        };
        match file.format {
            Some(RecognizedFormat::NpmLockfile) => {
                lockfile_hashes.insert(file.relative_path.clone(), hash_str(&content));
                lockfiles_by_dir.insert(dir, content);
            }
            Some(RecognizedFormat::NpmManifest) => {
                manifests_by_dir.insert(dir, content);
            }
            Some(RecognizedFormat::RubyGemsLockfile) => {
                lockfile_hashes.insert(file.relative_path.clone(), hash_str(&content));
                ruby_lockfiles.push((file.relative_path.clone(), content));
            }
            _ => {}
        }
    }

    let mut dirs: BTreeSet<String> = BTreeSet::new();
    dirs.extend(manifests_by_dir.keys().cloned());
    dirs.extend(lockfiles_by_dir.keys().cloned());

    let mut inputs: Vec<(String, Option<String>, Option<String>)> = Vec::new();
    for dir in dirs {
        let lock_rel = if dir == "." {
            "package-lock.json".to_string()
        } else {
            format!("{dir}/package-lock.json")
        };
        inputs.push((
            lock_rel,
            manifests_by_dir.remove(&dir),
            lockfiles_by_dir.remove(&dir),
        ));
    }

    let borrowed: Vec<(&str, Option<&str>, Option<&str>)> = inputs
        .iter()
        .map(|(p, m, l)| (p.as_str(), m.as_deref(), l.as_deref()))
        .collect();

    let mut inventory = parse_npm_workspace_lockfiles(&project_key, &borrowed);
    issues.extend(inventory.issues.clone());

    for (rel_path, content) in ruby_lockfiles {
        let ruby_inv = parse_gemfile_lock(&project_key, &content, &rel_path);
        issues.extend(ruby_inv.issues);
        if inventory.root_id.is_none() {
            inventory.root_id = ruby_inv.root_id;
        }
        inventory.occurrences.extend(ruby_inv.occurrences);
        inventory.edges.extend(ruby_inv.edges);
        for (k, v) in ruby_inv.reverse_edges {
            inventory.reverse_edges.entry(k).or_default().extend(v);
        }
    }

    if opts.check_installed {
        let _drift = observe_installed_npm(opts.root, &mut inventory.occurrences, &Utc::now().to_rfc3339());
    }

    let mut coverage_entries: Vec<QueryCoverageEntry> = Vec::new();
    let mut advisories_map: BTreeMap<String, Advisory> = BTreeMap::new();
    let mut findings: Vec<Finding> = Vec::new();
    let mut checked_count = 0u64;
    let mut failed_count = 0u64;
    let mut excluded_count = 0u64;
    let mut not_requested_count = 0u64;
    let mut unresolved_count = 0u64;
    let mut sources = Vec::new();
    let mut affected_occ_ids: BTreeSet<String> = BTreeSet::new();
    let mut affected_versions: BTreeSet<String> = BTreeSet::new();
    let mut affected_routes: BTreeSet<String> = BTreeSet::new();
    let mut unknown_routes: BTreeSet<String> = BTreeSet::new();
    let mut path_lower_bound = false;

    let (logical_routes, routes_lb) = inventory.count_logical_routes(10_000);
    if routes_lb {
        path_lower_bound = true;
    }

    let dest = if opts.destination.is_empty() {
        OSV_API_DESTINATION
    } else {
        opts.destination
    };

    if opts.mode == ScanMode::LocalOnly {
        for occ in &inventory.occurrences {
            if occ.relative_locator.is_empty() {
                continue;
            }
            not_requested_count += 1;
            coverage_entries.push(QueryCoverageEntry {
                query_key: format!(
                    "{}/{}@{}",
                    occ.ecosystem,
                    occ.canonical_name,
                    occ.version.exact_value().unwrap_or("unresolved")
                ),
                ecosystem: occ.ecosystem.clone(),
                package_name: occ.canonical_name.clone(),
                version: occ.version.exact_value().map(str::to_string),
                status: LookupCoverageStatus::NotRequested,
                reason: Some("Advisory data has not been checked (local-only mode).".to_string()),
                retryable: false,
                last_known_evidence: None,
            });
        }
        sources.push(SourceStatus {
            source_id: "local-only".to_string(),
            display_name: "Advisory lookup not requested".to_string(),
            revision: None,
            freshness: SourceFreshness::NotRequested,
            updated_at: None,
            is_sample: false,
            note: Some("Advisory data has not been checked.".to_string()),
        });
    } else {
        // Enforce backend consent allowlist strictly before ANY outbound lookup call.
        let decision = authorize_outbound_keys(dest, &inventory.occurrences, opts.consent_policy)
            .map_err(|e| EngineError::Lookup(e.to_string()))?;

        for ex in &decision.excluded_entries {
            excluded_count += 1;
            coverage_entries.push(QueryCoverageEntry {
                query_key: format!("{}/{}@{}", ex.ecosystem, ex.package_name, ex.version),
                ecosystem: ex.ecosystem.clone(),
                package_name: ex.package_name.clone(),
                version: if ex.version == "unresolved" {
                    None
                } else {
                    Some(ex.version.clone())
                },
                status: LookupCoverageStatus::Excluded,
                reason: Some(ex.reason.clone()),
                retryable: false,
                last_known_evidence: None,
            });
        }

        for blocked in &decision.blocked_unseen_keys {
            unresolved_count += 1;
            coverage_entries.push(QueryCoverageEntry {
                query_key: blocked.clone(),
                ecosystem: blocked.split('/').next().unwrap_or("npm").to_string(),
                package_name: blocked
                    .split('/')
                    .nth(1)
                    .and_then(|s| s.split('@').next())
                    .unwrap_or("unknown")
                    .to_string(),
                version: blocked.split('@').nth(1).map(str::to_string),
                status: LookupCoverageStatus::Unresolved,
                reason: Some(if decision.revoked {
                    "Project outbound consent was revoked.".to_string()
                } else {
                    "Unseen public package requires explicit consent review before lookup."
                        .to_string()
                }),
                retryable: false,
                last_known_evidence: None,
            });
        }

        if let Some(lookup) = opts.lookup {
            sources.push(lookup.source_status());
            if !decision.authorized_keys.is_empty() {
                let responses = lookup.query_keys(&decision.authorized_keys);
                let mut hits: BTreeMap<(String, String, String), Vec<String>> = BTreeMap::new();
                for key in &decision.authorized_keys {
                    let formatted = key.formatted();
                    match responses.get(&formatted) {
                        Some(LookupResult::Ok { advisory_ids }) => {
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
                                if let Ok(adv) = lookup.fetch_advisory(adv_id) {
                                    advisories_map.entry(adv_id.clone()).or_insert(adv);
                                }
                                for occ in &inventory.occurrences {
                                    if occ.ecosystem == key.ecosystem
                                        && occ.canonical_name == key.canonical_name
                                        && occ.version.exact_value() == Some(key.exact_version.as_str())
                                    {
                                        hits.entry((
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
                        Some(LookupResult::Failed { reason, retryable }) => {
                            failed_count += 1;
                            coverage_entries.push(QueryCoverageEntry {
                                query_key: formatted,
                                ecosystem: key.ecosystem.clone(),
                                package_name: key.canonical_name.clone(),
                                version: Some(key.exact_version.clone()),
                                status: LookupCoverageStatus::Failed,
                                reason: Some(reason.clone()),
                                retryable: *retryable,
                                last_known_evidence: None,
                            });
                            for occ in &inventory.occurrences {
                                if occ.ecosystem == key.ecosystem
                                    && occ.canonical_name == key.canonical_name
                                    && occ.version.exact_value() == Some(key.exact_version.as_str())
                                {
                                    let (paths, trunc) =
                                        inventory.paths_to_occurrence(&occ.id, DEFAULT_MAX_PATHS_PER_TARGET);
                                    if trunc {
                                        path_lower_bound = true;
                                    }
                                    for p in &paths {
                                        unknown_routes.insert(p.route_id.clone());
                                    }
                                }
                            }
                        }
                        Some(LookupResult::OutOfScope { reason }) => {
                            excluded_count += 1;
                            coverage_entries.push(QueryCoverageEntry {
                                query_key: formatted,
                                ecosystem: key.ecosystem.clone(),
                                package_name: key.canonical_name.clone(),
                                version: Some(key.exact_version.clone()),
                                status: LookupCoverageStatus::Excluded,
                                reason: Some(reason.clone()),
                                retryable: false,
                                last_known_evidence: None,
                            });
                        }
                        None => {
                            failed_count += 1;
                            coverage_entries.push(QueryCoverageEntry {
                                query_key: formatted,
                                ecosystem: key.ecosystem.clone(),
                                package_name: key.canonical_name.clone(),
                                version: Some(key.exact_version.clone()),
                                status: LookupCoverageStatus::Failed,
                                reason: Some("Missing advisory transport response.".to_string()),
                                retryable: true,
                                last_known_evidence: None,
                            });
                        }
                    }
                }

                for ((ecosystem, pkg, adv_id), mut occ_ids) in hits {
                    occ_ids.sort();
                    occ_ids.dedup();
                    let mut paths = Vec::new();
                    let mut versions = BTreeSet::new();
                    for oid in &occ_ids {
                        affected_occ_ids.insert(oid.clone());
                        if let Some(occ) = inventory.occurrence_by_id(oid) {
                            if let Some(v) = occ.version.exact_value() {
                                versions.insert(v.to_string());
                                affected_versions.insert(v.to_string());
                            }
                        }
                        let (mut p, trunc) =
                            inventory.paths_to_occurrence(oid, DEFAULT_MAX_PATHS_PER_TARGET);
                        if trunc {
                            path_lower_bound = true;
                        }
                        for route in &p {
                            affected_routes.insert(route.route_id.clone());
                        }
                        paths.append(&mut p);
                    }
                    let adv = advisories_map.get(&adv_id);
                    findings.push(Finding {
                        id: stable_id("fnd", &[&project_key, &ecosystem, &pkg, &adv_id]),
                        project_key: project_key.clone(),
                        ecosystem,
                        canonical_package: pkg,
                        advisory_id: adv_id,
                        aliases: adv.map(|a| a.aliases.clone()).unwrap_or_default(),
                        affected_versions: versions.into_iter().collect(),
                        affected_occurrence_ids: occ_ids,
                        affected_paths: paths,
                        unknown_paths: vec![],
                        path_count_is_lower_bound: path_lower_bound,
                        evidence_state: EvidenceState::Affected,
                        severity: adv
                            .and_then(|a| a.severities.first().cloned())
                            .unwrap_or(SeverityValue::Unavailable {
                                reason: "Upstream severity unavailable.".to_string(),
                            }),
                        patch_candidates: vec![],
                        unknowns: vec![],
                        review_status: ReviewStatus::Open,
                        local_installation_state: LocalInstallationState::NotChecked,
                    });
                }
            }
        } else {
            // Live OSV client is wired in step 13; never fall back to demo fixtures.
            sources.push(SourceStatus {
                source_id: "osv-unavailable".to_string(),
                display_name: "OSV live client unavailable".to_string(),
                revision: None,
                freshness: SourceFreshness::Unavailable,
                updated_at: None,
                is_sample: false,
                note: Some("Live advisory lookup client is scheduled for step 13.".to_string()),
            });
            for key in &decision.authorized_keys {
                failed_count += 1;
                coverage_entries.push(QueryCoverageEntry {
                    query_key: key.formatted(),
                    ecosystem: key.ecosystem.clone(),
                    package_name: key.canonical_name.clone(),
                    version: Some(key.exact_version.clone()),
                    status: LookupCoverageStatus::Failed,
                    reason: Some("Live advisory lookup client is not configured in this build.".to_string()),
                    retryable: true,
                    last_known_evidence: None,
                });
            }
        }
    }

    coverage_entries.sort_by(|a, b| a.query_key.cmp(&b.query_key));

    let complete = opts.mode == ScanMode::LocalOnly
        || (failed_count == 0 && unresolved_count == 0);
    let status = if complete {
        EnvelopeStatus::Completed
    } else {
        EnvelopeStatus::Incomplete
    };

    let advisory_groups = if opts.mode == ScanMode::LocalOnly || !complete {
        None
    } else {
        Some(findings.len() as u64)
    };
    let distinct_affected_versions = if opts.mode == ScanMode::LocalOnly || !complete {
        None
    } else {
        Some(affected_versions.len() as u64)
    };

    let portable_project_name = if !inventory.project_name.is_empty()
        && inventory.project_name != "unknown"
        && inventory.project_name != "workspace"
    {
        inventory.project_name.clone()
    } else {
        "project".to_string()
    };

    let ended_at = Utc::now().to_rfc3339();
    let envelope = ProtocolEnvelope {
        schema_version: PROTOCOL_SCHEMA_VERSION.to_string(),
        request_id,
        scan_id,
        status,
        coverage: CoverageSummary {
            scope_description: "npm".to_string(),
            denominator: checked_count + failed_count + unresolved_count,
            checked_count,
            failed_count,
            unresolved_count,
            unsupported_count: preview.unsupported_files.len() as u64,
            excluded_count,
            stale_count: 0,
            not_requested_count,
            complete,
            entries: coverage_entries,
            sources,
        },
        payload: ScanReport {
            scan: ScanMetadata {
                project_key: project_key.clone(),
                project_name: portable_project_name.clone(),
                scope_description: "npm".to_string(),
                lockfile_hashes,
                parser_version: inventory.parser_version,
                started_at,
                ended_at,
                mode: opts.mode,
                is_sample: false,
                canceled: false,
            },
            counts: ScanCounts {
                advisory_groups,
                distinct_affected_versions,
                physical_occurrences: inventory.occurrences.len() as u64,
                logical_routes,
                affected_occurrences: affected_occ_ids.len() as u64,
                affected_routes: affected_routes.len() as u64,
                unknown_routes: unknown_routes.len() as u64,
                path_count_is_lower_bound: path_lower_bound,
            },
            occurrences: inventory.occurrences,
            edges: inventory.edges,
            advisories: advisories_map.into_values().collect(),
            findings,
        },
        issues,
    };

    if let Some(store) = opts.storage {
        let root_str = fs::canonicalize(opts.root)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let _ = store.upsert_project(&project_key, &preview.root_display_name, &root_str);
        let _ = store.save_scan_snapshot(&envelope);
    }

    Ok(envelope)
}

/// Compares two persisted snapshots from SQLite without modifying historical records.
pub fn compare_persisted_snapshots(
    store: &Storage,
    baseline_scan_id: &str,
    target_scan_id: &str,
    baseline_label: &str,
    target_label: &str,
) -> Result<philon_radar_core::ComparisonReport, EngineError> {
    let base = store
        .get_scan(baseline_scan_id)
        .map_err(|e| EngineError::Lookup(e.to_string()))?
        .ok_or_else(|| EngineError::Lookup(format!("Baseline scan '{baseline_scan_id}' not found.")))?;
    let target = store
        .get_scan(target_scan_id)
        .map_err(|e| EngineError::Lookup(e.to_string()))?
        .ok_or_else(|| EngineError::Lookup(format!("Target scan '{target_scan_id}' not found.")))?;
    Ok(philon_radar_core::compare_scans(
        &base.scan_id,
        &base.payload,
        &base.coverage,
        &target.scan_id,
        &target.payload,
        &target.coverage,
        baseline_label,
        target_label,
    ))
}

#[allow(clippy::too_many_arguments)]
fn canceled_envelope(
    request_id: String,
    scan_id: String,
    project_key: String,
    project_name: String,
    mode: ScanMode,
    started_at: String,
    ended_at: String,
    issues: Vec<DiagnosticIssue>,
) -> ProtocolEnvelope<ScanReport> {
    ProtocolEnvelope {
        schema_version: PROTOCOL_SCHEMA_VERSION.to_string(),
        request_id,
        scan_id,
        status: EnvelopeStatus::Canceled,
        coverage: CoverageSummary {
            scope_description: "npm".to_string(),
            denominator: 0,
            checked_count: 0,
            failed_count: 0,
            unresolved_count: 0,
            unsupported_count: 0,
            excluded_count: 0,
            stale_count: 0,
            not_requested_count: 0,
            complete: false,
            entries: vec![],
            sources: vec![],
        },
        payload: ScanReport {
            scan: ScanMetadata {
                project_key,
                project_name,
                scope_description: "npm".to_string(),
                lockfile_hashes: BTreeMap::new(),
                parser_version: "canceled".to_string(),
                started_at,
                ended_at,
                mode,
                is_sample: false,
                canceled: true,
            },
            counts: ScanCounts {
                advisory_groups: None,
                distinct_affected_versions: None,
                physical_occurrences: 0,
                logical_routes: 0,
                affected_occurrences: 0,
                affected_routes: 0,
                unknown_routes: 0,
                path_count_is_lower_bound: false,
            },
            occurrences: vec![],
            edges: vec![],
            advisories: vec![],
            findings: vec![],
        },
        issues,
    }
}
