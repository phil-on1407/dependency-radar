use std::collections::{BTreeMap, BTreeSet};

use crate::model::{
    ComparisonGroup, ComparisonOutcome, ComparisonReport, CoverageSummary, EvidenceState, Finding,
    LocalObservationStatus, LookupCoverageStatus, ScanReport,
};

fn sorted_direct_parents(paths: &[crate::model::DependencyPath]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for path in paths {
        set.insert(path.direct_parent.clone());
    }
    set.into_iter().collect()
}

fn target_has_incomplete_package(coverage: &CoverageSummary, ecosystem: &str, package: &str) -> bool {
    coverage.entries.iter().any(|entry| {
        entry.ecosystem.eq_ignore_ascii_case(ecosystem)
            && entry.package_name.eq_ignore_ascii_case(package)
            && matches!(
                entry.status,
                LookupCoverageStatus::Failed
                    | LookupCoverageStatus::Unresolved
                    | LookupCoverageStatus::Unsupported
                    | LookupCoverageStatus::Stale
            )
    })
}

/// Compares a baseline scan and a target scan by stable `(ecosystem, canonical_package, advisory_id)`.
/// Incomplete target coverage prevents any `ResolvedInLockfile` claim and yields `Unverified`.
#[allow(clippy::too_many_arguments)]
pub fn compare_scans(
    baseline_scan_id: &str,
    baseline: &ScanReport,
    baseline_coverage: &CoverageSummary,
    target_scan_id: &str,
    target: &ScanReport,
    target_coverage: &CoverageSummary,
    baseline_label: &str,
    target_label: &str,
) -> ComparisonReport {
    let equivalent_scope = baseline.scan.scope_description == target.scan.scope_description;

    let mut source_revisions = BTreeMap::new();
    let mut source_changes = Vec::new();
    for src in &baseline_coverage.sources {
        let rev = src.revision.clone().unwrap_or_else(|| "unknown".to_string());
        source_revisions.insert(format!("baseline:{}", src.source_id), rev);
    }
    for src in &target_coverage.sources {
        let rev = src.revision.clone().unwrap_or_else(|| "unknown".to_string());
        let b_rev = source_revisions.get(&format!("baseline:{}", src.source_id)).cloned();
        if let Some(prev) = b_rev {
            if prev != rev {
                source_changes.push(format!(
                    "Source '{}' revision changed from {} to {}.",
                    src.source_id, prev, rev
                ));
            }
        }
        source_revisions.insert(format!("target:{}", src.source_id), rev);
    }

    // Group baseline and target affected findings by stable technical identity.
    let mut baseline_by_id: BTreeMap<(String, String, String), &Finding> = BTreeMap::new();
    for finding in &baseline.findings {
        if finding.evidence_state == EvidenceState::Affected {
            baseline_by_id.insert(
                (
                    finding.ecosystem.clone(),
                    finding.canonical_package.clone(),
                    finding.advisory_id.clone(),
                ),
                finding,
            );
        }
    }

    let mut target_by_id: BTreeMap<(String, String, String), &Finding> = BTreeMap::new();
    for finding in &target.findings {
        if finding.evidence_state == EvidenceState::Affected {
            target_by_id.insert(
                (
                    finding.ecosystem.clone(),
                    finding.canonical_package.clone(),
                    finding.advisory_id.clone(),
                ),
                finding,
            );
        }
    }

    // Collect unknown routes on the target keyed by `(ecosystem, canonical_package)`.
    let mut target_unknown_by_pkg: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for finding in &target.findings {
        if finding.evidence_state == EvidenceState::Unverified || !finding.unknown_paths.is_empty()
        {
            let entry = target_unknown_by_pkg
                .entry((finding.ecosystem.clone(), finding.canonical_package.clone()))
                .or_default();
            for route in sorted_direct_parents(&finding.unknown_paths) {
                entry.insert(route);
            }
        }
    }

    let mut all_keys: BTreeSet<(String, String, String)> = BTreeSet::new();
    all_keys.extend(baseline_by_id.keys().cloned());
    all_keys.extend(target_by_id.keys().cloned());

    let mut groups = Vec::new();
    for key in all_keys {
        let (ecosystem, canonical_package, advisory_id) = key.clone();
        let b = baseline_by_id.get(&key).copied();
        let t = target_by_id.get(&key).copied();

        let aliases = b
            .or(t)
            .map(|f| f.aliases.clone())
            .unwrap_or_default();

        let b_routes: Vec<String> = b
            .map(|f| sorted_direct_parents(&f.affected_paths))
            .unwrap_or_default();
        let t_routes: Vec<String> = t
            .map(|f| sorted_direct_parents(&f.affected_paths))
            .unwrap_or_default();

        let b_set: BTreeSet<&str> = b_routes.iter().map(String::as_str).collect();
        let t_set: BTreeSet<&str> = t_routes.iter().map(String::as_str).collect();

        let unknown_routes: Vec<String> = target_unknown_by_pkg
            .get(&(ecosystem.clone(), canonical_package.clone()))
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default();

        let pkg_incomplete = !target_coverage.complete
            && (target_has_incomplete_package(target_coverage, &ecosystem, &canonical_package)
                || !unknown_routes.is_empty());

        let (outcome, resolved_routes, introduced_routes, reason) = if !equivalent_scope {
            (
                ComparisonOutcome::Unverified,
                vec![],
                vec![],
                "Baseline and target scan scopes are not equivalent.".to_string(),
            )
        } else if pkg_incomplete {
            (
                ComparisonOutcome::Unverified,
                vec![],
                vec![],
                format!(
                    "Target lookup for {ecosystem}/{canonical_package} is incomplete. Previous finding remains unverified."
                ),
            )
        } else if !t_routes.is_empty() && !b_routes.is_empty() {
            let resolved: Vec<String> = b_routes
                .iter()
                .filter(|r| !t_set.contains(r.as_str()))
                .cloned()
                .collect();
            let introduced: Vec<String> = t_routes
                .iter()
                .filter(|r| !b_set.contains(r.as_str()))
                .cloned()
                .collect();
            (
                ComparisonOutcome::Remaining,
                resolved,
                introduced,
                format!(
                    "{} of {} affected route(s) remain open in the target lockfile.",
                    t_routes.len(),
                    b_routes.len().max(t_routes.len())
                ),
            )
        } else if !t_routes.is_empty() {
            (
                ComparisonOutcome::Introduced,
                vec![],
                t_routes.clone(),
                "Advisory finding appears in target scan without a baseline match.".to_string(),
            )
        } else {
            (
                ComparisonOutcome::ResolvedInLockfile,
                b_routes.clone(),
                vec![],
                "No remaining affected routes in target lockfile; installed copies have not been checked."
                    .to_string(),
            )
        };

        groups.push(ComparisonGroup {
            ecosystem,
            canonical_package,
            advisory_id,
            aliases,
            outcome,
            baseline_affected_routes: b_routes,
            target_affected_routes: t_routes,
            resolved_routes,
            introduced_routes,
            target_unknown_routes: unknown_routes,
            reason,
        });
    }

    // Also surface any standalone target unknown package groups if baseline had no findings.
    if groups.is_empty() && !target_coverage.complete {
        for ((ecosystem, canonical_package), unknown_set) in &target_unknown_by_pkg {
            groups.push(ComparisonGroup {
                ecosystem: ecosystem.clone(),
                canonical_package: canonical_package.clone(),
                advisory_id: "unverified-coverage".to_string(),
                aliases: vec![],
                outcome: ComparisonOutcome::Unverified,
                baseline_affected_routes: vec![],
                target_affected_routes: vec![],
                resolved_routes: vec![],
                introduced_routes: vec![],
                target_unknown_routes: unknown_set.iter().cloned().collect(),
                reason: format!(
                    "Target lookup for {ecosystem}/{canonical_package} is incomplete and cannot establish a clean baseline."
                ),
            });
        }
    }

    let overall_outcome = if !equivalent_scope
        || !target_coverage.complete
        || groups
            .iter()
            .any(|g| g.outcome == ComparisonOutcome::Unverified)
    {
        ComparisonOutcome::Unverified
    } else if groups
        .iter()
        .any(|g| g.outcome == ComparisonOutcome::Remaining)
    {
        ComparisonOutcome::Remaining
    } else if groups
        .iter()
        .any(|g| g.outcome == ComparisonOutcome::Introduced)
    {
        ComparisonOutcome::Introduced
    } else if groups
        .iter()
        .any(|g| g.outcome == ComparisonOutcome::ResolvedInLockfile)
    {
        ComparisonOutcome::ResolvedInLockfile
    } else {
        ComparisonOutcome::NoApplicableFindings
    };

    let mut local_drift_notes = Vec::new();
    let mut observed_any = false;
    for occ in &target.occurrences {
        if let Some(obs) = &occ.observation {
            observed_any = true;
            if obs.status == Some(LocalObservationStatus::Different)
                || obs.matches_lockfile == Some(false)
            {
                local_drift_notes.push(format!(
                    "Installed drift at {}: lockfile expects {}, observed {} installed.",
                    occ.relative_locator,
                    occ.version.exact_value().unwrap_or("unresolved"),
                    obs.installed_version.as_deref().unwrap_or("unknown")
                ));
            } else if obs.status == Some(LocalObservationStatus::Unreadable) {
                local_drift_notes.push(format!(
                    "Installed copy at {} could not be read: {}.",
                    occ.relative_locator,
                    obs.note.as_deref().unwrap_or("unreadable metadata")
                ));
            }
        }
    }
    if !observed_any {
        local_drift_notes.push(
            "Installed node_modules copies are not checked in lockfile-only mode.".to_string(),
        );
    } else if local_drift_notes.is_empty() {
        local_drift_notes.push(
            "All checked installed copies matched the target lockfile (unchecked entries remain separate)."
                .to_string(),
        );
    }

    ComparisonReport {
        baseline_scan_id: baseline_scan_id.to_string(),
        target_scan_id: target_scan_id.to_string(),
        baseline_label: baseline_label.to_string(),
        target_label: target_label.to_string(),
        equivalent_scope,
        source_revisions,
        overall_outcome,
        groups,
        source_changes,
        local_drift_notes,
    }
}
