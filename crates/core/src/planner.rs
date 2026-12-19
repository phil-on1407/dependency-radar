mod package;
pub use package::{package_reviews, Compatibility, PackageReview, ParentCheck, ReleaseReview};

use std::collections::{BTreeMap, BTreeSet};

use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};

use crate::advisory::{AdvisoryLookup, LookupKey, LookupResult};
use crate::consent::ProjectConsentPolicy;
use crate::explain::filter_safe_https_references;
use crate::model::{DependencyEdge, EdgeKind, EdgeTarget, EvidenceState, ScanReport};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    LockfileOnly,
    ManifestMinorOrPatch,
    ManifestMajor,
    UpstreamNoFix,
    ParentBlocked,
    NeedsReview,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockingConstraint {
    pub parent_package: String,
    pub requested_range: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum CandidateRecheckStatus {
    CleanVerified,
    HasOtherAdvisories { advisory_ids: Vec<String> },
    Unavailable { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpgradeCandidate {
    pub target_version: String,
    pub is_major: bool,
    pub change_kind: ChangeKind,
    pub blockers: Vec<BlockingConstraint>,
    pub recheck_status: CandidateRecheckStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectParentRemediation {
    pub direct_parent: String,
    pub target_package: String,
    pub ecosystem: String,
    pub current_versions: Vec<String>,
    pub advisory_ids: Vec<String>,
    pub candidates: Vec<UpgradeCandidate>,
    pub peer_constraints: Vec<String>,
    pub runtime_notes: Vec<String>,
    pub touched_workspaces: Vec<String>,
    pub regression_areas: Vec<String>,
    pub upstream_links: Vec<String>,
    pub is_estimate: bool,
    pub recommended_parent_release: Option<String>, // Never invented; always None unless upstream provides verified evidence.
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpgradePlan {
    pub project_key: String,
    pub groups: Vec<DirectParentRemediation>,
    pub assumptions: Vec<String>,
    pub unavailable_checks: Vec<String>,
    pub read_only_guarantee: String,
}

fn parse_semver_loose(raw: &str) -> Option<Version> {
    let trimmed = raw.trim().trim_start_matches('v');
    Version::parse(trimmed).ok()
}

fn range_allows_version(ecosystem: &str, range: &str, version_str: &str) -> Option<bool> {
    let range = range.trim();
    let ver = parse_semver_loose(version_str)?;
    if ecosystem == "npm" {
        if let Ok(pin) = Version::parse(range) {
            return Some(pin.cmp_precedence(&ver).is_eq());
        }
        if !range.starts_with(['=', '^', '~', '<', '>', '*']) {
            if !range.split('.').any(|part| matches!(part, "x" | "X" | "*")) {
                return None;
            }
            let wildcard = range.replace(['X', 'x'], "*");
            return Some(VersionReq::parse(&wildcard).ok()?.matches(&ver));
        }
    } else if ecosystem != "crates.io" {
        return None;
    }
    Some(VersionReq::parse(range).ok()?.matches(&ver))
}

fn is_major_bump(current_versions: &[String], candidate: &str) -> bool {
    let Some(cand_v) = parse_semver_loose(candidate) else {
        return false;
    };
    for cur in current_versions {
        if let Some(cur_v) = parse_semver_loose(cur) {
            if cand_v.major != cur_v.major {
                return true;
            }
        }
    }
    false
}

impl ScanReport {
    /// Only project a single target when it covers every locked version in this row.
    pub fn derive_patch_candidates(&mut self) {
        let reviews = package_reviews(self);
        for finding in &mut self.findings {
            finding.patch_candidates.clear();
            if finding.evidence_state != EvidenceState::Affected {
                continue;
            }
            let Some(review) = reviews.iter().find(|p| {
                p.ecosystem == finding.ecosystem && p.package == finding.canonical_package
            }) else {
                continue;
            };
            let Some(targets) = review.targets_for(&finding.affected_versions) else {
                continue;
            };
            if targets.len() != 1 {
                continue;
            }
            let parents: BTreeSet<_> = finding
                .affected_paths
                .iter()
                .map(|p| p.direct_parent.clone())
                .collect();
            for parent in parents {
                finding.patch_candidates.push(crate::PatchCandidate {
                    direct_parent:parent,package_name:finding.canonical_package.clone(),
                    target_version:targets[0].clone(),is_estimate:true,
                    note:Some("Package-wide candidate from recorded ranges. Check parents and recheck the target before upgrading.".into()),
                });
            }
        }
    }
}

fn recheck_candidate(
    ecosystem: &str,
    pkg: &str,
    candidate_version: &str,
    project_key: &str,
    lookup: Option<&dyn AdvisoryLookup>,
    consent: Option<&ProjectConsentPolicy>,
) -> CandidateRecheckStatus {
    let Some(client) = lookup else {
        return CandidateRecheckStatus::Unavailable {
            reason: "No advisory lookup client configured for candidate recheck.".to_string(),
        };
    };
    let key_str = format!("{ecosystem}/{pkg}@{candidate_version}");
    let source = client.source_status();
    if source.freshness != crate::SourceFreshness::Fresh {
        return CandidateRecheckStatus::Unavailable {
            reason: "The advisory source is not current.".into(),
        };
    }
    if let Some(policy) = consent {
        if policy.revoked
            || policy.project_key != project_key
            || policy.destination != crate::OSV_API_DESTINATION
            || !policy.approved_keys.contains(&key_str)
        {
            return CandidateRecheckStatus::Unavailable {
                reason: format!("Candidate {key_str} needs exact project approval."),
            };
        }
    } else if source.source_id == "osv" {
        return CandidateRecheckStatus::Unavailable {
            reason: "Approve the public target before consulting OSV.".into(),
        };
    }

    let lk = LookupKey {
        ecosystem: ecosystem.to_string(),
        canonical_name: pkg.to_string(),
        exact_version: candidate_version.to_string(),
    };
    let mut res = client.query_keys(&[lk]);
    recheck_status(res.remove(&key_str))
}

pub fn recheck_status(result: Option<LookupResult>) -> CandidateRecheckStatus {
    match result {
        Some(LookupResult::Ok { advisory_ids }) if advisory_ids.is_empty() => {
            CandidateRecheckStatus::CleanVerified
        }
        Some(LookupResult::Ok { advisory_ids }) => {
            CandidateRecheckStatus::HasOtherAdvisories { advisory_ids }
        }
        Some(LookupResult::Partial { reason, .. } | LookupResult::Failed { reason, .. }) => {
            CandidateRecheckStatus::Unavailable { reason }
        }
        Some(LookupResult::OutOfScope { reason }) => CandidateRecheckStatus::Unavailable { reason },
        None => CandidateRecheckStatus::Unavailable {
            reason: "Lookup returned no response for candidate.".to_string(),
        },
    }
}

/// Builds a read-only remediation plan grouped by direct parent without inventing parent releases
/// or modifying any repository files.
pub fn build_upgrade_plan(
    report: &ScanReport,
    lookup: Option<&dyn AdvisoryLookup>,
    consent: Option<&ProjectConsentPolicy>,
) -> UpgradePlan {
    let occurrences: BTreeMap<_, _> = report.occurrences.iter().map(|o| (&o.id, o)).collect();
    let mut assumptions = vec![
        "Candidates cover the recorded package ranges. No parent release version is invented."
            .into(),
        "Check registry availability and run project tests before applying an upgrade.".into(),
    ];
    let mut unavailable_checks = Vec::new();
    let mut grouped = Vec::new();
    for package in package_reviews(report) {
        for release in &package.releases {
            let mut parents = BTreeSet::new();
            let mut workspaces = BTreeSet::new();
            let mut areas = BTreeSet::new();
            for f in report.findings.iter().filter(|f| {
                f.ecosystem == package.ecosystem
                    && f.canonical_package == package.package
                    && release.advisory_ids.contains(&f.advisory_id)
            }) {
                for path in &f.affected_paths {
                    if path
                        .occurrence_ids
                        .last()
                        .and_then(|id| occurrences.get(id))
                        .and_then(|o| o.version.exact_value())
                        != Some(&release.current)
                    {
                        continue;
                    }
                    parents.insert(path.direct_parent.clone());
                    if let Some(root) = path
                        .occurrence_ids
                        .first()
                        .and_then(|id| occurrences.get(id))
                    {
                        workspaces.insert(root.workspace.clone());
                    }
                    areas.insert(format!(
                        "{:?} via {}",
                        path.effective_scope, path.direct_parent
                    ));
                }
            }
            if parents.is_empty() {
                parents.insert(package.package.clone());
            }
            let links = filter_safe_https_references(
                &report
                    .advisories
                    .iter()
                    .filter(|a| release.advisory_ids.contains(&a.id))
                    .flat_map(|a| a.references.iter().map(|r| r.url.clone()))
                    .collect::<Vec<_>>(),
            );
            let blockers: Vec<_> = release
                .parents
                .iter()
                .filter(|p| p.status != Compatibility::Allowed)
                .map(|p| BlockingConstraint {
                    parent_package: p.parent.clone(),
                    requested_range: p.range.clone(),
                    reason: match p.status {
                        Compatibility::Blocked => {
                            format!("{} excludes the target in {}.", p.range, p.file)
                        }
                        _ => format!(
                            "Verify the constraint in {} with the package manager.",
                            p.file
                        ),
                    },
                })
                .collect();
            let status = match &release.target {
                Some(v) if release.public => recheck_candidate(
                    &package.ecosystem,
                    &package.package,
                    v,
                    &report.scan.project_key,
                    lookup,
                    consent,
                ),
                _ => CandidateRecheckStatus::Unavailable {
                    reason: "No supported public target for this release line.".into(),
                },
            };
            if let CandidateRecheckStatus::Unavailable { reason } = &status {
                if !unavailable_checks.contains(reason) {
                    unavailable_checks.push(reason.clone());
                }
            }
            for parent in parents {
                let change_kind = match release.compatibility {
                    _ if release.target.is_none() => ChangeKind::UpstreamNoFix,
                    Compatibility::Unknown => ChangeKind::NeedsReview,
                    Compatibility::Blocked if parent != package.package => {
                        ChangeKind::ParentBlocked
                    }
                    _ if release.major => ChangeKind::ManifestMajor,
                    Compatibility::Blocked => ChangeKind::ManifestMinorOrPatch,
                    Compatibility::Allowed => ChangeKind::LockfileOnly,
                };
                grouped.push(DirectParentRemediation {
                    direct_parent: parent,
                    target_package: package.package.clone(),
                    ecosystem: package.ecosystem.clone(),
                    current_versions: vec![release.current.clone()],
                    advisory_ids: release.advisory_ids.iter().cloned().collect(),
                    candidates: vec![UpgradeCandidate {
                        target_version: release.target.clone().unwrap_or_else(|| "none".into()),
                        is_major: release.major,
                        change_kind,
                        blockers: blockers.clone(),
                        recheck_status: status.clone(),
                    }],
                    peer_constraints: release
                        .parents
                        .iter()
                        .filter(|p| p.kind == EdgeKind::Peer)
                        .map(|p| format!("{} requires {}", p.parent, p.range))
                        .collect(),
                    runtime_notes: release
                        .parents
                        .iter()
                        .filter(|p| p.kind == EdgeKind::Runtime)
                        .map(|p| format!("{} requires {}", p.parent, p.range))
                        .collect(),
                    touched_workspaces: workspaces.iter().cloned().collect(),
                    regression_areas: areas.iter().cloned().collect(),
                    upstream_links: links.clone(),
                    is_estimate: true,
                    recommended_parent_release: None,
                });
            }
        }
    }

    if grouped.is_empty() {
        assumptions
            .push("No affected findings require upgrade planning in this snapshot.".to_string());
    }

    UpgradePlan {
        project_key: report.scan.project_key.clone(),
        groups: grouped,
        assumptions,
        unavailable_checks,
        read_only_guarantee:
            "Upgrade plan is read-only; no project files or dependencies were modified.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::advisory::LookupError;
    use crate::model::{
        Advisory, Occurrence, AdvisoryAffected, AdvisoryProvenance, AdvisoryRange, AdvisoryRangeEvent, AdvisoryReference,
        DependencyPath, EdgeConfidence, Finding, LocalInstallationState, ResolvedVersion,
        ReviewStatus, ScanCounts, ScanMetadata, ScanMode, SeverityValue, SourceClassification,
        SourceFreshness, SourceStatus,
    };
    use crate::protocol::RelativeSourceLocation;

    struct MockRecheckLookup;
    impl AdvisoryLookup for MockRecheckLookup {
        fn source_status(&self) -> SourceStatus {
            SourceStatus {
                source_id: "mock".to_string(),
                display_name: "Mock".to_string(),
                revision: Some("1".to_string()),
                freshness: SourceFreshness::Fresh,
                updated_at: None,
                is_sample: false,
                note: None,
            }
        }
        fn query_keys(&self, keys: &[LookupKey]) -> BTreeMap<String, LookupResult> {
            let mut out = BTreeMap::new();
            for k in keys {
                let ids = if k.exact_version == "4.17.21" {
                    vec!["OTHER-ADV-999".to_string()]
                } else {
                    vec![]
                };
                out.insert(k.formatted(), LookupResult::Ok { advisory_ids: ids });
            }
            out
        }
        fn fetch_advisory(&self, id: &str) -> Result<Advisory, LookupError> {
            Err(LookupError::NotFound { id: id.to_string() })
        }
        fn retry_key(&self, key: &LookupKey) -> LookupResult {
            self.query_keys(std::slice::from_ref(key)).remove(&key.formatted()).unwrap()
        }
    }

    fn mk_occ(id: &str, name: &str, ver: &str) -> Occurrence {
        Occurrence {
            id: id.to_string(),
            relative_locator: format!("node_modules/{name}"),
            workspace: ".".to_string(),
            ecosystem: "npm".to_string(),
            original_name: name.to_string(),
            canonical_name: name.to_string(),
            version: ResolvedVersion::Exact { value: ver.to_string() },
            source_classification: SourceClassification::PublicRegistry,
            target_platform: None,
            observation: None,
            is_dev: false,
            is_optional: false,
        }
    }

    #[test]
    fn a_repeat_of_the_same_advisory_or_an_incomplete_lookup_is_not_clean() {
        let hit=LookupResult::Ok{advisory_ids:vec!["ADV".into()]};
        assert!(matches!(recheck_status(Some(hit)),CandidateRecheckStatus::HasOtherAdvisories{..}));
        assert!(matches!(recheck_status(Some(LookupResult::Partial{advisory_ids:vec![],reason:"page".into(),retryable:true})),CandidateRecheckStatus::Unavailable{..}));
        assert!(matches!(recheck_status(None),CandidateRecheckStatus::Unavailable{..}));
        assert_eq!(recheck_status(Some(LookupResult::Ok{advisory_ids:vec![]})),CandidateRecheckStatus::CleanVerified);
    }

    #[test]
    fn recheck_requires_the_exact_target_and_matching_project() {
        let mut policy=ProjectConsentPolicy{project_key:"proj".into(),destination:crate::OSV_API_DESTINATION.into(),
            duration:crate::ConsentDuration::Remembered,approved_keys:["npm/lodash@4.17.20".into()].into(),revoked:false};
        let run=|p:&ProjectConsentPolicy|recheck_candidate("npm","lodash","4.17.21","proj",Some(&MockRecheckLookup),Some(p));
        assert!(matches!(run(&policy),CandidateRecheckStatus::Unavailable{..}));
        policy.approved_keys.insert("npm/lodash@4.17.21".into());
        assert!(matches!(run(&policy),CandidateRecheckStatus::HasOtherAdvisories{..}));
        policy.project_key="elsewhere".into();
        assert!(matches!(run(&policy),CandidateRecheckStatus::Unavailable{..}));
    }

    #[test]
    fn npm_pins_and_unverified_syntax_are_never_treated_as_caret_ranges() {
        assert_eq!(range_allows_version("npm","1.2.3","1.2.4"),Some(false));
        assert_eq!(range_allows_version("npm","^1.2.3","1.2.4"),Some(true));
        assert_eq!(range_allows_version("npm","workspace:*","1.2.4"),None);
        assert_eq!(range_allows_version("Maven","1.2.3","1.2.4"),None);
    }

    #[test]
    fn covers_blocker_on_one_path_major_only_other_advisory_missing_fix_and_no_invented_parent() {
        let report = ScanReport {
            scan: ScanMetadata {
                project_key: "proj".to_string(),
                project_name: "proj".to_string(),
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
                advisory_groups: Some(3),
                distinct_affected_versions: Some(3),
                physical_occurrences: 5,
                logical_routes: 4,
                affected_occurrences: 3,
                affected_routes: 4,
                unknown_routes: 0,
                path_count_is_lower_bound: false,
            },
            occurrences: vec![
                mk_occ("root", "app", "1.0.0"),
                mk_occ("p_ok", "parent-ok", "1.0.0"),
                mk_occ("p_blk", "parent-blocked", "1.0.0"),
                mk_occ("lodash", "lodash", "4.17.20"),
                mk_occ("major_pkg", "major-pkg", "1.2.0"),
                mk_occ("nofix_pkg", "nofix-pkg", "0.5.0"),
            ],
            edges: vec![
                DependencyEdge {
                    parent_id: "p_ok".to_string(),
                    target: EdgeTarget::Occurrence { id: "lodash".to_string() },
                    requested_name: "lodash".to_string(),
                    requested_range: "^4.17.20".to_string(),
                    kind: EdgeKind::Runtime,
                    source_location: RelativeSourceLocation { file: "package-lock.json".to_string(), line: Some(1), column: None, locator: None },
                    confidence: EdgeConfidence::Exact,
                },
                DependencyEdge {
                    parent_id: "p_blk".to_string(),
                    target: EdgeTarget::Occurrence { id: "lodash".to_string() },
                    requested_name: "lodash".to_string(),
                    requested_range: "=4.17.20".to_string(),
                    kind: EdgeKind::Dev,
                    source_location: RelativeSourceLocation { file: "package-lock.json".to_string(), line: Some(2), column: None, locator: None },
                    confidence: EdgeConfidence::Exact,
                },
                DependencyEdge {
                    parent_id: "root".to_string(),
                    target: EdgeTarget::Occurrence { id: "major_pkg".to_string() },
                    requested_name: "major-pkg".to_string(),
                    requested_range: "^1.2.0".to_string(),
                    kind: EdgeKind::Runtime,
                    source_location: RelativeSourceLocation { file: "package-lock.json".to_string(), line: Some(3), column: None, locator: None },
                    confidence: EdgeConfidence::Exact,
                },
            ],
            advisories: vec![
                Advisory {
                    id: "ADV-LODASH".to_string(),
                    source: "mock".to_string(),
                    aliases: vec![],
                    modified: None,
                    withdrawn: None,
                    summary: "lodash issue".to_string(),
                    affected: vec![AdvisoryAffected {
                        ecosystem: "npm".to_string(),
                        package_name: "lodash".to_string(),
                        ranges: vec![AdvisoryRange {
                            range_type: "SEMVER".to_string(),
                            events: vec![
                                AdvisoryRangeEvent { introduced: Some("0".to_string()), fixed: None, last_affected: None },
                                AdvisoryRangeEvent { introduced: None, fixed: Some("4.17.21".to_string()), last_affected: None },
                            ],
                        }],
                    }],
                    severities: vec![],
                    references: vec![AdvisoryReference { ref_type: "ADVISORY".to_string(), url: "https://example.com/adv-lodash".to_string() }],
                    provenance: AdvisoryProvenance { source_id: "mock".to_string(), revision: "1".to_string(), is_sample: false, freshness: SourceFreshness::Fresh },
                },
                Advisory {
                    id: "ADV-MAJOR".to_string(),
                    source: "mock".to_string(),
                    aliases: vec![],
                    modified: None,
                    withdrawn: None,
                    summary: "major only".to_string(),
                    affected: vec![AdvisoryAffected {
                        ecosystem: "npm".to_string(),
                        package_name: "major-pkg".to_string(),
                        ranges: vec![AdvisoryRange {
                            range_type: "SEMVER".to_string(),
                            events: vec![
                                AdvisoryRangeEvent { introduced: Some("0".to_string()), fixed: None, last_affected: None },
                                AdvisoryRangeEvent { introduced: None, fixed: Some("2.0.0".to_string()), last_affected: None },
                            ],
                        }],
                    }],
                    severities: vec![],
                    references: vec![],
                    provenance: AdvisoryProvenance { source_id: "mock".to_string(), revision: "1".to_string(), is_sample: false, freshness: SourceFreshness::Fresh },
                },
                Advisory {
                    id: "ADV-NOFIX".to_string(),
                    source: "mock".to_string(),
                    aliases: vec![],
                    modified: None,
                    withdrawn: None,
                    summary: "no fix".to_string(),
                    affected: vec![],
                    severities: vec![],
                    references: vec![AdvisoryReference { ref_type: "ADVISORY".to_string(), url: "https://example.com/nofix".to_string() }],
                    provenance: AdvisoryProvenance { source_id: "mock".to_string(), revision: "1".to_string(), is_sample: false, freshness: SourceFreshness::Fresh },
                },
            ],
            findings: vec![
                Finding {
                    id: "f_lodash".to_string(),
                    project_key: "proj".to_string(),
                    ecosystem: "npm".to_string(),
                    canonical_package: "lodash".to_string(),
                    advisory_id: "ADV-LODASH".to_string(),
                    aliases: vec![],
                    affected_versions: vec!["4.17.20".to_string()],
                    affected_occurrence_ids: vec!["lodash".to_string()],
                    affected_paths: vec![
                        DependencyPath {
                            route_id: "r1".to_string(),
                            direct_parent: "parent-ok".to_string(),
                            effective_scope: EdgeKind::Runtime,
                            steps: vec!["app".to_string(), "parent-ok".to_string(), "lodash".to_string()],
                            occurrence_ids: vec!["root".to_string(), "p_ok".to_string(), "lodash".to_string()],
                            truncated: false,
                        },
                        DependencyPath {
                            route_id: "r2".to_string(),
                            direct_parent: "parent-blocked".to_string(),
                            effective_scope: EdgeKind::Dev,
                            steps: vec!["app".to_string(), "parent-blocked".to_string(), "lodash".to_string()],
                            occurrence_ids: vec!["root".to_string(), "p_blk".to_string(), "lodash".to_string()],
                            truncated: false,
                        },
                    ],
                    unknown_paths: vec![],
                    path_count_is_lower_bound: false,
                    evidence_state: EvidenceState::Affected,
                    severity: SeverityValue::Unavailable { reason: "test".to_string() },
                    patch_candidates: vec![],
                    unknowns: vec![],
                    review_status: ReviewStatus::Open,
                    local_installation_state: LocalInstallationState::NotChecked,
                },
                Finding {
                    id: "f_major".to_string(),
                    project_key: "proj".to_string(),
                    ecosystem: "npm".to_string(),
                    canonical_package: "major-pkg".to_string(),
                    advisory_id: "ADV-MAJOR".to_string(),
                    aliases: vec![],
                    affected_versions: vec!["1.2.0".to_string()],
                    affected_occurrence_ids: vec!["major_pkg".to_string()],
                    affected_paths: vec![DependencyPath {
                        route_id: "r3".to_string(),
                        direct_parent: "major-pkg".to_string(),
                        effective_scope: EdgeKind::Runtime,
                        steps: vec!["app".to_string(), "major-pkg".to_string()],
                        occurrence_ids: vec!["root".to_string(), "major_pkg".to_string()],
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
                },
                Finding {
                    id: "f_nofix".to_string(),
                    project_key: "proj".to_string(),
                    ecosystem: "npm".to_string(),
                    canonical_package: "nofix-pkg".to_string(),
                    advisory_id: "ADV-NOFIX".to_string(),
                    aliases: vec![],
                    affected_versions: vec!["0.5.0".to_string()],
                    affected_occurrence_ids: vec!["nofix_pkg".to_string()],
                    affected_paths: vec![],
                    unknown_paths: vec![],
                    path_count_is_lower_bound: false,
                    evidence_state: EvidenceState::Affected,
                    severity: SeverityValue::Unavailable { reason: "test".to_string() },
                    patch_candidates: vec![],
                    unknowns: vec![],
                    review_status: ReviewStatus::Open,
                    local_installation_state: LocalInstallationState::NotChecked,
                },
            ],
        };

        let plan = build_upgrade_plan(&report, Some(&MockRecheckLookup), None);
        assert!(plan.read_only_guarantee.contains("read-only"));

        // Never invents a parent release version.
        for g in &plan.groups {
            assert!(g.recommended_parent_release.is_none());
        }

        // Blocker detected on lodash path; candidate recheck detects OTHER-ADV-999.
        let lodash_grp = plan.groups.iter().find(|g| g.target_package == "lodash").unwrap();
        assert_eq!(lodash_grp.candidates[0].change_kind, ChangeKind::ParentBlocked);
        assert!(!lodash_grp.candidates[0].blockers.is_empty());
        assert!(matches!(
            &lodash_grp.candidates[0].recheck_status,
            CandidateRecheckStatus::HasOtherAdvisories { advisory_ids } if advisory_ids.contains(&"OTHER-ADV-999".to_string())
        ));

        // Major-only option is flagged explicitly.
        let major_grp = plan.groups.iter().find(|g| g.target_package == "major-pkg").unwrap();
        assert!(major_grp.candidates[0].is_major);
        assert_eq!(major_grp.candidates[0].change_kind, ChangeKind::ManifestMajor);

        // Missing fix preserves upstream link.
        let nofix_grp = plan.groups.iter().find(|g| g.target_package == "nofix-pkg").unwrap();
        assert_eq!(nofix_grp.candidates[0].change_kind, ChangeKind::UpstreamNoFix);
        assert_eq!(nofix_grp.upstream_links, vec!["https://example.com/nofix"]);
    }
}
