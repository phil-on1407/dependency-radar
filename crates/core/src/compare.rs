use std::collections::{BTreeMap, BTreeSet};

use crate::model::{
    Advisory, ComparisonChangeCause, ComparisonGroup, ComparisonOutcome, ComparisonReport,
    CoverageSummary, DependencyPath, EdgeKind, EvidenceState, Finding, LocalObservationStatus,
    LookupCoverageStatus, ScanReport,
};

fn sorted_direct_parents(paths: &[DependencyPath]) -> Vec<String> {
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
            && entry.status != LookupCoverageStatus::Checked
    })
}

type Identity = (String, String, String);

fn affected_by_id(report: &ScanReport) -> BTreeMap<Identity, &Finding> {
    report.findings.iter().filter(|f| f.evidence_state == EvidenceState::Affected)
        .map(|f| ((f.ecosystem.clone(), f.canonical_package.clone(), f.advisory_id.clone()), f))
        .collect()
}

fn identities(f: &Finding) -> impl Iterator<Item = Identity> + '_ {
    std::iter::once(&f.advisory_id).chain(&f.aliases)
        .map(|id| (f.ecosystem.clone(), f.canonical_package.clone(), id.clone()))
}

fn effective_scope_set(paths: &[DependencyPath]) -> BTreeSet<EdgeKind> {
    paths.iter().map(|p| p.effective_scope).collect()
}

/// Compares a baseline scan and a target scan by reconciled `(ecosystem, canonical_package, advisory_identity)`.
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
    let equivalent_scope = baseline.scan.scope_description == target.scan.scope_description
        && (baseline.scan.project_key == target.scan.project_key || (baseline.scan.is_sample && target.scan.is_sample))
        && baseline.scan.mode == target.scan.mode && baseline.scan.mode != crate::model::ScanMode::LocalOnly;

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

    // Track workspace presence and package versions across baseline vs target to distinguish
    // newly disclosed issues (unchanged lockfile version) from newly installed dependencies.
    let baseline_workspaces: BTreeSet<&str> = baseline.occurrences.iter().map(|o| o.workspace.as_str()).collect();
    let target_workspaces: BTreeSet<&str> = target.occurrences.iter().map(|o| o.workspace.as_str()).collect();
    let removed_workspaces: BTreeSet<&str> = baseline_workspaces.difference(&target_workspaces).copied().collect();

    let mut baseline_versions: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for occ in &baseline.occurrences {
        if let Some(v) = occ.version.exact_value() {
            baseline_versions
                .entry((occ.ecosystem.clone(), occ.canonical_name.clone()))
                .or_default()
                .insert(v.to_string());
        }
    }

    let mut target_advisories: BTreeMap<&str, &Advisory> = BTreeMap::new();
    for adv in &target.advisories {
        target_advisories.insert(adv.id.as_str(), adv);
    }

    // Preserve source IDs. Only one-to-one alias matches can rename a finding.
    let baseline_by_id = affected_by_id(baseline);
    let mut target_by_id = affected_by_id(target);
    let mut index: BTreeMap<Identity, BTreeSet<&Identity>> = BTreeMap::new();
    for (key, f) in &baseline_by_id {
        for alias in identities(f) {
            index.entry(alias).or_default().insert(key);
        }
    }
    let mut matches: BTreeMap<Identity, BTreeSet<Identity>> = BTreeMap::new();
    let mut conflicts = BTreeSet::new();
    for (key, f) in &target_by_id {
        let candidates: BTreeSet<_> = identities(f).filter_map(|id| index.get(&id))
            .flatten().copied().collect();
        if candidates.len() > 1 {
            conflicts.extend(candidates.into_iter().cloned());
        } else if let Some(old) = candidates.first() {
            matches.entry((*old).clone()).or_default().insert(key.clone());
        }
    }
    for (old, new) in matches {
        if new.len() != 1 || conflicts.contains(&old) || target_by_id.contains_key(&old) {
            if new.len() > 1 { conflicts.insert(old); }
            continue;
        }
        if let Some(key) = new.first() {
            if !baseline_by_id.contains_key(key) {
                if let Some(finding) = target_by_id.remove(key) {
                    target_by_id.insert(old, finding);
                }
            }
        }
    }

    let mut target_unknown_by_pkg: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for finding in &target.findings {
        if finding.evidence_state == EvidenceState::Unverified || !finding.unknown_paths.is_empty() {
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
        let (ecosystem, canonical_package, _reconciled_id) = key.clone();
        let b = baseline_by_id.get(&key).copied();
        let t = target_by_id.get(&key).copied();
        let primary = b.or(t).unwrap();
        let advisory_id = primary.advisory_id.clone();

        let mut alias_set: BTreeSet<String> = BTreeSet::new();
        if let Some(bf) = b {
            alias_set.extend(bf.aliases.iter().cloned());
        }
        if let Some(tf) = t {
            alias_set.extend(tf.aliases.iter().cloned());
            if tf.advisory_id != advisory_id {
                alias_set.insert(tf.advisory_id.clone());
            }
        }
        alias_set.remove(&advisory_id);
        let aliases: Vec<String> = alias_set.into_iter().collect();

        let b_paths: Vec<DependencyPath> = b.map(|f| f.affected_paths.clone()).unwrap_or_default();
        let t_paths: Vec<DependencyPath> = t.map(|f| f.affected_paths.clone()).unwrap_or_default();
        let b_routes: Vec<String> = sorted_direct_parents(&b_paths);
        let t_routes: Vec<String> = sorted_direct_parents(&t_paths);

        let b_set: BTreeSet<&str> = b_routes.iter().map(String::as_str).collect();
        let t_set: BTreeSet<&str> = t_routes.iter().map(String::as_str).collect();

        let unknown_routes: Vec<String> = target_unknown_by_pkg
            .get(&(ecosystem.clone(), canonical_package.clone()))
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default();

        let pkg_incomplete = (!target_coverage.complete && t.is_none())
            || target_has_incomplete_package(target_coverage, &ecosystem, &canonical_package)
            || target_unknown_by_pkg.contains_key(&(ecosystem.clone(), canonical_package.clone()));

        let withdrawn_ts = target_advisories
            .get(advisory_id.as_str())
            .and_then(|adv| adv.withdrawn.clone());

        let (outcome, change_cause, resolved_routes, introduced_routes, withdrawn_reason, reason) =
            if !equivalent_scope {
                (
                    ComparisonOutcome::Unverified,
                    Some(ComparisonChangeCause::SourceOutage),
                    vec![],
                    vec![],
                    None,
                    "Baseline and target scan scopes are not equivalent.".to_string(),
                )
            } else if conflicts.contains(&key) && t.is_none() {
                (
                    ComparisonOutcome::Unverified, None, vec![], vec![], None,
                    "Conflicting advisory aliases require review against a common source revision.".into(),
                )
            } else if pkg_incomplete {
                (
                    ComparisonOutcome::Unverified,
                    Some(ComparisonChangeCause::SourceOutage),
                    vec![],
                    vec![],
                    None,
                    format!(
                        "Target lookup for {ecosystem}/{canonical_package} is incomplete. Previous finding remains unverified."
                    ),
                )
            } else if let Some(w_date) = withdrawn_ts {
                (
                    ComparisonOutcome::Withdrawn,
                    Some(ComparisonChangeCause::AdvisoryWithdrawn),
                    b_routes.clone(),
                    vec![],
                    Some(format!("Advisory marked withdrawn at {w_date}.")),
                    format!("Advisory {advisory_id} was withdrawn upstream on {w_date}."),
                )
            } else if t.is_none() && b.is_some_and(|prior| target.occurrences.iter().any(|occ| {
                occ.ecosystem == ecosystem && occ.canonical_name == canonical_package
                    && occ.version.exact_value().is_some_and(|v| prior.affected_versions.iter().any(|old| old == v))
            })) {
                (
                    ComparisonOutcome::Unverified,
                    None,
                    vec![],
                    vec![],
                    None,
                    "A previously affected version is still locked. The changed advisory match does not establish a lockfile fix.".into(),
                )
            } else if b.is_some() && t.is_some() && (b_routes.is_empty() || t_routes.is_empty()) {
                (
                    ComparisonOutcome::Remaining,
                    None,
                    vec![],
                    vec![],
                    None,
                    "The package remains affected. Route details are incomplete.".into(),
                )
            } else if b.is_some() && t.is_some() {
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
                let b_scopes = effective_scope_set(&b_paths);
                let t_scopes = effective_scope_set(&t_paths);
                let moved = !resolved.is_empty() && !introduced.is_empty() && t_routes.len() == b_routes.len();
                let scope_changed = b_scopes != t_scopes;
                if scope_changed && resolved.is_empty() && introduced.is_empty() {
                    (
                        ComparisonOutcome::ScopeChanged,
                        Some(ComparisonChangeCause::ScopeChanged),
                        resolved,
                        introduced,
                        None,
                        format!("Dependency scope changed for {canonical_package} while remaining affected."),
                    )
                } else {
                    (
                        ComparisonOutcome::Remaining,
                        if moved {
                            Some(ComparisonChangeCause::MovedPackage)
                        } else {
                            Some(ComparisonChangeCause::LockfileUpdated)
                        },
                        resolved,
                        introduced,
                        None,
                        format!(
                            "{} of {} affected route(s) remain open in the target lockfile.",
                            t_routes.len(),
                            b_routes.len().max(t_routes.len())
                        ),
                    )
                }
            } else if t.is_some() {
                let target_vers: BTreeSet<&str> = t
                    .map(|f| f.affected_versions.iter().map(String::as_str).collect())
                    .unwrap_or_default();
                let base_vers = baseline_versions.get(&(ecosystem.clone(), canonical_package.clone()));
                let same_version_already_present = base_vers
                    .map(|bv| target_vers.iter().any(|tv| bv.contains(*tv)))
                    .unwrap_or(false);
                if same_version_already_present {
                    (
                        ComparisonOutcome::Introduced,
                        Some(ComparisonChangeCause::NewlyDisclosed),
                        vec![],
                        t_routes.clone(),
                        None,
                        "Newly disclosed advisory matches a package version already present in the baseline lockfile.".to_string(),
                    )
                } else {
                    (
                        ComparisonOutcome::Introduced,
                        Some(ComparisonChangeCause::NewlyInstalled),
                        vec![],
                        t_routes.clone(),
                        None,
                        "Advisory finding appears due to a newly installed dependency or version in target scan.".to_string(),
                    )
                }
            } else {
                let caused_by_ws_removal = !removed_workspaces.is_empty()
                    && b.map(|bf| {
                        bf.affected_occurrence_ids.iter().all(|oid| {
                            baseline
                                .occurrences
                                .iter()
                                .find(|o| &o.id == oid)
                                .map(|o| removed_workspaces.contains(o.workspace.as_str()))
                                .unwrap_or(false)
                        })
                    })
                    .unwrap_or(false);
                (
                    ComparisonOutcome::ResolvedInLockfile,
                    if caused_by_ws_removal {
                        Some(ComparisonChangeCause::RemovedWorkspace)
                    } else {
                        Some(ComparisonChangeCause::LockfileUpdated)
                    },
                    b_routes.clone(),
                    vec![],
                    None,
                    if caused_by_ws_removal {
                        "Affected workspace was removed from the target scan scope.".to_string()
                    } else {
                        "No remaining affected routes in target lockfile; installed copies have not been checked.".to_string()
                    },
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
            change_cause,
            baseline_paths: b_paths,
            target_paths: t_paths,
            withdrawn_reason,
        });
    }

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
                change_cause: Some(ComparisonChangeCause::SourceOutage),
                baseline_paths: vec![],
                target_paths: vec![],
                withdrawn_reason: None,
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
        .any(|g| g.outcome == ComparisonOutcome::ScopeChanged)
    {
        ComparisonOutcome::ScopeChanged
    } else if groups
        .iter()
        .any(|g| g.outcome == ComparisonOutcome::Introduced)
    {
        ComparisonOutcome::Introduced
    } else if groups
        .iter()
        .any(|g| g.outcome == ComparisonOutcome::Withdrawn)
    {
        ComparisonOutcome::Withdrawn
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        LocalObservation, ResolvedVersion, ReviewStatus, ScanCounts, ScanMetadata, ScanMode,
        SeverityValue, SourceClassification, LocalInstallationState, Occurrence,
    };
    use crate::protocol::RelativeSourceLocation;

    fn cov(complete: bool) -> CoverageSummary {
        CoverageSummary {
            scope_description: "npm".to_string(),
            denominator: 1,
            checked_count: if complete { 1 } else { 0 },
            failed_count: if complete { 0 } else { 1 },
            unresolved_count: 0,
            unsupported_count: 0,
            excluded_count: 0,
            stale_count: 0,
            not_requested_count: 0,
            complete,
            entries: vec![],
            sources: vec![],
        }
    }

    fn base_report(occs: Vec<Occurrence>, findings: Vec<Finding>) -> ScanReport {
        ScanReport {
            scan: ScanMetadata {
                project_key: "p".to_string(),
                project_name: "p".to_string(),
                scope_description: "npm".to_string(),
                lockfile_hashes: Default::default(),
                parser_version: "test".to_string(),
                started_at: "2026-12-19T00:00:00Z".to_string(),
                ended_at: "2026-12-19T00:00:00Z".to_string(),
                mode: ScanMode::AuthorizedOnline,
                is_sample: false,
                canceled: false,
            },
            counts: ScanCounts {
                advisory_groups: Some(findings.len() as u64),
                distinct_affected_versions: Some(findings.len() as u64),
                physical_occurrences: occs.len() as u64,
                logical_routes: 1,
                affected_occurrences: 0,
                affected_routes: 0,
                unknown_routes: 0,
                path_count_is_lower_bound: false,
            },
            occurrences: occs,
            edges: vec![],
            advisories: vec![],
            findings,
        }
    }

    fn mk_occ(id: &str, ws: &str, name: &str, ver: &str, obs: Option<LocalObservation>) -> Occurrence {
        Occurrence {
            id: id.to_string(),
            relative_locator: format!("node_modules/{name}"),
            workspace: ws.to_string(),
            ecosystem: "npm".to_string(),
            original_name: name.to_string(),
            canonical_name: name.to_string(),
            version: ResolvedVersion::Exact { value: ver.to_string() },
            source_classification: SourceClassification::PublicRegistry,
            target_platform: None,
            observation: obs,
            is_dev: false,
            is_optional: false,
        }
    }

    fn mk_finding(id: &str, pkg: &str, ver: &str, occ_id: &str, parent: &str, scope: EdgeKind) -> Finding {
        Finding {
            id: format!("f_{id}"),
            project_key: "p".to_string(),
            ecosystem: "npm".to_string(),
            canonical_package: pkg.to_string(),
            advisory_id: id.to_string(),
            aliases: vec![],
            affected_versions: vec![ver.to_string()],
            affected_occurrence_ids: vec![occ_id.to_string()],
            affected_paths: vec![DependencyPath {
                route_id: format!("r_{parent}"),
                direct_parent: parent.to_string(),
                effective_scope: scope,
                steps: vec!["root".to_string(), parent.to_string(), pkg.to_string()],
                occurrence_ids: vec!["root".to_string(), occ_id.to_string()],
                truncated: false,
            }],
            unknown_paths: vec![],
            path_count_is_lower_bound: false,
            evidence_state: EvidenceState::Affected,
            severity: SeverityValue::Unavailable { reason: "test".to_string() },
            patch_candidates: vec![],
            unknowns: vec![],
            review_status: ReviewStatus::Open,
            local_installation_state: LocalInstallationState::NotChecked,
        }
    }

    #[test]
    fn feed_revisions_preserve_ambiguous_aliases_without_merging_records() {
        let finding = |id:&str| {
            let mut f=mk_finding(id,"pkg","1.0.0","a","pkg",EdgeKind::Runtime);
            f.aliases=vec!["CVE-2026-1111".into()];
            f
        };
        let coverage = |rev:&str| {
            let mut c=cov(true);
            c.sources.push(crate::SourceStatus {
                source_id:"feed".into(), display_name:"Feed".into(), revision:Some(rev.into()),
                freshness:crate::SourceFreshness::Fresh, updated_at:None, is_sample:false, note:None,
            });
            c
        };
        let base=base_report(vec![],vec![finding("GHSA-A")]);
        let target=base_report(vec![],vec![finding("GHSA-B")]);
        let cmp=compare_scans("s",&base,&coverage("1"),"t",&target,&coverage("2"),"A","B");
        assert_eq!(cmp.overall_outcome,ComparisonOutcome::Remaining);
        assert_eq!(cmp.source_changes.len(),1);
        let conflict=base_report(vec![],vec![finding("GHSA-B"),finding("GHSA-C")]);
        let cmp=compare_scans("s",&base,&coverage("1"),"t",&conflict,&coverage("3"),"A","C");
        assert_eq!(cmp.groups.len(),3);
        assert_eq!(cmp.overall_outcome,ComparisonOutcome::Unverified);
        assert!(cmp.groups.iter().all(|g|g.outcome!=ComparisonOutcome::ResolvedInLockfile));
    }

    #[test]
    fn affected_without_paths_is_still_open() {
        let mut target = base_report(vec![mk_occ("a", ".", "pkg", "1.0.0", None)],
            vec![mk_finding("ADV", "pkg", "1.0.0", "a", "pkg", EdgeKind::Runtime)]);
        let base = target.clone();
        target.findings[0].affected_paths.clear();
        let cmp = compare_scans("a", &base, &cov(true), "b", &target, &cov(true), "A", "B");
        assert_eq!(cmp.overall_outcome, ComparisonOutcome::Remaining);
        assert!(cmp.groups[0].resolved_routes.is_empty());
        let empty = base_report(vec![], vec![]);
        let cmp = compare_scans("a", &empty, &cov(true), "b", &target, &cov(true), "A", "B");
        assert_eq!(cmp.overall_outcome, ComparisonOutcome::Introduced);
    }

    #[test]
    fn excluded_or_unchanged_package_cannot_be_claimed_as_fixed() {
        let base = base_report(vec![mk_occ("a", ".", "pkg", "1.0.0", None)],
            vec![mk_finding("ADV", "pkg", "1.0.0", "a", "pkg", EdgeKind::Runtime)]);
        let target = base_report(vec![mk_occ("b", ".", "pkg", "2.0.0", None)], vec![]);
        let mut coverage = cov(true);
        coverage.entries.push(crate::model::QueryCoverageEntry {
            query_key: "npm/pkg@2.0.0".into(), ecosystem:"npm".into(), package_name:"pkg".into(),
            version: Some("2.0.0".into()), status: LookupCoverageStatus::Excluded,
            reason: Some("Private source".into()), retryable:false, last_known_evidence:None,
        });
        let cmp = compare_scans("a", &base, &cov(true), "b", &target, &coverage, "A", "B");
        assert_eq!(cmp.overall_outcome, ComparisonOutcome::Unverified);
        let target = base_report(base.occurrences.clone(), vec![]);
        let cmp = compare_scans("a", &base, &cov(true), "b", &target, &cov(true), "A", "B");
        assert_eq!(cmp.overall_outcome, ComparisonOutcome::Unverified);
    }

    #[test]
    fn missing_pnpm_inventory_cannot_resolve_a_previous_finding() {
        let base = base_report(
            vec![mk_occ("a", "apps/a", "@demo/widget", "2.0.0", None)],
            vec![mk_finding("ADV", "@demo/widget", "2.0.0", "a", "widget", EdgeKind::Runtime)],
        );
        let mut partial = cov(false);
        partial.failed_count = 0;
        partial.unresolved_count = 1;
        let target = base_report(vec![], vec![]);
        let cmp = compare_scans("a", &base, &cov(true), "b", &target, &partial, "A", "B");
        assert_eq!(cmp.groups[0].outcome, ComparisonOutcome::Unverified);
    }

    #[test]
    fn distinguishes_moved_removed_workspace_newly_disclosed_scope_changed_and_residual_drift() {
        let base = base_report(
            vec![
                mk_occ("o_old", "apps/old", "pkg-a", "1.0.0", None),
                mk_occ("o_same", ".", "pkg-disclosed", "1.0.0", None),
                mk_occ("o_scope", ".", "pkg-scope", "1.0.0", None),
            ],
            vec![
                mk_finding("ADV-WS", "pkg-a", "1.0.0", "o_old", "parent-a", EdgeKind::Runtime),
                mk_finding("ADV-SCOPE", "pkg-scope", "1.0.0", "o_scope", "parent-s", EdgeKind::Runtime),
            ],
        );

        let drift_obs = LocalObservation {
            installed_version: Some("4.17.20".to_string()),
            matches_lockfile: Some(false),
            status: Some(LocalObservationStatus::Different),
            observed_name: Some("lodash".to_string()),
            observed_lookup_key: None,
            observed_at: "2026-12-19T00:00:00Z".to_string(),
            source_location: RelativeSourceLocation { file: "package-lock.json".to_string(), line: None, column: None, locator: None },
            note: Some("old copy still on disk".to_string()),
        };

        let target = base_report(
            vec![
                mk_occ("o_same", ".", "pkg-disclosed", "1.0.0", None),
                mk_occ("o_scope", ".", "pkg-scope", "1.0.0", None),
                mk_occ("o_lodash", ".", "lodash", "4.17.21", Some(drift_obs)),
            ],
            vec![
                mk_finding("ADV-NEW-DISC", "pkg-disclosed", "1.0.0", "o_same", "parent-d", EdgeKind::Runtime),
                mk_finding("ADV-SCOPE", "pkg-scope", "1.0.0", "o_scope", "parent-s", EdgeKind::Dev),
            ],
        );

        let cmp = compare_scans("s1", &base, &cov(true), "s2", &target, &cov(true), "B", "C");

        let ws_grp = cmp.groups.iter().find(|g| g.advisory_id == "ADV-WS").unwrap();
        assert_eq!(ws_grp.outcome, ComparisonOutcome::ResolvedInLockfile);
        assert_eq!(ws_grp.change_cause, Some(ComparisonChangeCause::RemovedWorkspace));

        let disc_grp = cmp.groups.iter().find(|g| g.advisory_id == "ADV-NEW-DISC").unwrap();
        assert_eq!(disc_grp.outcome, ComparisonOutcome::Introduced);
        assert_eq!(disc_grp.change_cause, Some(ComparisonChangeCause::NewlyDisclosed));

        let scope_grp = cmp.groups.iter().find(|g| g.advisory_id == "ADV-SCOPE").unwrap();
        assert_eq!(scope_grp.outcome, ComparisonOutcome::ScopeChanged);

        // Residual older installed copy stays visible even when lockfile is fixed!
        assert!(cmp.local_drift_notes.iter().any(|n| n.contains("4.17.20") && n.contains("4.17.21")));
    }
}
