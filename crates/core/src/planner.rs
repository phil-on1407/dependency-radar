mod package;
pub use package::{package_reviews, PackageReview, ReleaseReview};

use std::collections::{BTreeMap, BTreeSet};

use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};

use crate::advisory::{AdvisoryLookup, LookupKey, LookupResult};
use crate::consent::ProjectConsentPolicy;
use crate::explain::filter_safe_https_references;
use crate::model::{
    Advisory, DependencyEdge, EdgeKind, EdgeTarget, EvidenceState, Occurrence, ScanReport,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    LockfileOnly,
    ManifestMinorOrPatch,
    ManifestMajor,
    UpstreamNoFix,
    ParentBlocked,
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
        if !range.starts_with(['=', '^', '~', '<', '>', '*']) { return None; }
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

/// A fixed event closes one interval. Only suggest it for versions in that
/// interval, and never combine same-named packages from different ecosystems.
fn collect_fixed_versions(advisory: Option<&Advisory>, ecosystem: &str, pkg: &str, versions: &[String]) -> Vec<String> {
    let Some(adv) = advisory.filter(|a| a.withdrawn.is_none()) else { return vec![] };
    let mut fixes = BTreeSet::new();
    let semver_versions: Vec<_> = versions.iter().filter_map(|v| parse_semver_loose(v)).collect();
    for affected in &adv.affected {
        if affected.ecosystem != ecosystem || affected.package_name != pkg { continue; }
        for range in &affected.ranges {
            if range.range_type != "SEMVER" { continue; }
            let mut introduced = None;
            for event in &range.events {
                if let Some(start) = &event.introduced {
                    introduced = Some(start.as_str());
                } else if event.last_affected.is_some() {
                    introduced = None;
                } else if let Some(end) = &event.fixed {
                    let (Some(start), Some(fix)) = (introduced.take(), parse_semver_loose(end)) else { continue };
                    if !semver_versions.is_empty() && semver_versions.len() == versions.len()
                        && semver_versions.iter().all(|v| {
                            (start == "0" || parse_semver_loose(start).is_some_and(|min| !v.cmp_precedence(&min).is_lt()))
                                && v.cmp_precedence(&fix).is_lt()
                        })
                    {
                        fixes.insert((fix, end.clone()));
                    }
                }
            }
        }
    }
    fixes.into_iter().map(|(_,raw)|raw).collect()
}

impl ScanReport {
    /// Recompute the presentation projection without modifying stored snapshots.
    pub fn derive_patch_candidates(&mut self) {
        let advisories: BTreeMap<_,_> = self.advisories.iter().map(|a|(a.id.as_str(),a)).collect();
        for finding in &mut self.findings {
            if finding.evidence_state != EvidenceState::Affected { continue; }
            let Some(adv) = advisories.get(finding.advisory_id.as_str()) else { continue };
            let versions = collect_fixed_versions(Some(adv), &finding.ecosystem, &finding.canonical_package, &finding.affected_versions);
            let parents:BTreeSet<_>=finding.affected_paths.iter().map(|p|p.direct_parent.clone()).collect();
            finding.patch_candidates.clear();
            for parent in parents {
                for target in &versions {
                    finding.patch_candidates.push(crate::PatchCandidate {
                        direct_parent:parent.clone(),
                        package_name:finding.canonical_package.clone(),
                        target_version:target.clone(),
                        is_estimate:true,
                        note:Some("Matching upstream fixed event. Recheck before updating.".into()),
                    });
                }
            }
        }
    }
}

fn recheck_candidate(
    ecosystem: &str,
    pkg: &str,
    candidate_version: &str,
    current_advisory_id: &str,
    lookup: Option<&dyn AdvisoryLookup>,
    consent: Option<&ProjectConsentPolicy>,
) -> CandidateRecheckStatus {
    let Some(client) = lookup else {
        return CandidateRecheckStatus::Unavailable {
            reason: "No advisory lookup client configured for candidate recheck.".to_string(),
        };
    };
    let key_str = format!("{ecosystem}/{pkg}@{candidate_version}");
    if let Some(policy) = consent {
        if policy.revoked {
            return CandidateRecheckStatus::Unavailable {
                reason: "Outbound consent is revoked for this project.".to_string(),
            };
        }
        if !policy.approved_keys.contains(&key_str)
            && !policy.approved_keys.iter().any(|k| k.starts_with(&format!("{ecosystem}/{pkg}@")))
        {
            return CandidateRecheckStatus::Unavailable {
                reason: format!("Candidate {key_str} requires explicit consent before recheck."),
            };
        }
    }

    let lk = LookupKey {
        ecosystem: ecosystem.to_string(),
        canonical_name: pkg.to_string(),
        exact_version: candidate_version.to_string(),
    };
    let mut res = client.query_keys(&[lk]);
    match res.remove(&key_str) {
        Some(LookupResult::Ok { advisory_ids }) => {
            let others: Vec<String> = advisory_ids
                .into_iter()
                .filter(|id| id != current_advisory_id)
                .collect();
            if others.is_empty() {
                CandidateRecheckStatus::CleanVerified
            } else {
                CandidateRecheckStatus::HasOtherAdvisories {
                    advisory_ids: others,
                }
            }
        }
        Some(LookupResult::Partial { reason, .. } | LookupResult::Failed { reason, .. }) => CandidateRecheckStatus::Unavailable { reason },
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
    let occ_by_id: BTreeMap<&str, &Occurrence> = report
        .occurrences
        .iter()
        .map(|o| (o.id.as_str(), o))
        .collect();
    let adv_by_id: BTreeMap<&str, &Advisory> = report
        .advisories
        .iter()
        .map(|a| (a.id.as_str(), a))
        .collect();

    let mut incoming_by_target: BTreeMap<&str, Vec<&DependencyEdge>> = BTreeMap::new();
    for edge in &report.edges {
        if let EdgeTarget::Occurrence { id } = &edge.target {
            incoming_by_target
                .entry(id.as_str())
                .or_default()
                .push(edge);
        }
    }

    let mut assumptions = vec![
        "Candidates are derived only from observed advisory fixed versions; no parent release version is ever invented.".to_string(),
        "Lockfile-only estimates assume registry availability and passing project tests after upgrading.".to_string(),
    ];
    let mut unavailable_checks = Vec::new();
    if lookup.is_none() {
        unavailable_checks.push(
            "Candidate advisory recheck was skipped because no advisory source is configured in this mode.".to_string(),
        );
    }

    // Group remediation entries by (direct_parent, ecosystem, target_package).
    let mut grouped: BTreeMap<(String, String, String), DirectParentRemediation> = BTreeMap::new();

    for finding in report.findings.iter().filter(|f| f.evidence_state == EvidenceState::Affected) {
        let adv = adv_by_id.get(finding.advisory_id.as_str()).copied();
        let fixed_versions = collect_fixed_versions(adv, &finding.ecosystem, &finding.canonical_package, &finding.affected_versions);
        let upstream_links = adv
            .map(|a| filter_safe_https_references(&a.references.iter().map(|r| r.url.clone()).collect::<Vec<_>>()))
            .unwrap_or_default();

        // Collect all affected direct parents from affected paths (or package itself if direct).
        let mut parent_paths: BTreeMap<String, Vec<&crate::model::DependencyPath>> = BTreeMap::new();
        for p in &finding.affected_paths {
            let parent = if p.direct_parent.is_empty() {
                finding.canonical_package.clone()
            } else {
                p.direct_parent.clone()
            };
            parent_paths.entry(parent).or_default().push(p);
        }
        if parent_paths.is_empty() {
            parent_paths.insert(finding.canonical_package.clone(), vec![]);
        }

        for (direct_parent, paths) in parent_paths {
            let mut touched_ws = BTreeSet::new();
            let mut peer_constraints = BTreeSet::new();
            let mut runtime_notes = BTreeSet::new();
            let mut regression_areas = BTreeSet::new();
            let mut path_edges: Vec<&DependencyEdge> = Vec::new();
            let mut is_direct = false;

            for p in &paths {
                if p.steps.len() <= 2 {
                    is_direct = true;
                }
                if let Some(leaf_id) = p.occurrence_ids.last() {
                    if let Some(occ) = occ_by_id.get(leaf_id.as_str()) {
                        touched_ws.insert(occ.workspace.clone());
                    }
                    if let Some(inc) = incoming_by_target.get(leaf_id.as_str()) {
                        for e in inc {
                            if p.occurrence_ids.iter().rev().nth(1) != Some(&e.parent_id) { continue; }
                            if e.kind == EdgeKind::Peer {
                                peer_constraints.insert(format!(
                                    "Peer requirement {} {} from {}",
                                    e.requested_name,
                                    e.requested_range,
                                    occ_by_id.get(e.parent_id.as_str()).map(|o| o.canonical_name.as_str()).unwrap_or("parent")
                                ));
                            }
                            if e.kind == EdgeKind::Runtime {
                                runtime_notes.insert("Touches Runtime dependency path.".to_string());
                            }
                            path_edges.push(*e);
                        }
                    }
                }
                if matches!(p.effective_scope, EdgeKind::Dev | EdgeKind::Build) {
                    regression_areas.insert(format!("CI / build tooling via '{direct_parent}'"));
                } else {
                    regression_areas.insert(format!("Runtime behavior via '{direct_parent}'"));
                }
            }
            if touched_ws.is_empty() {
                touched_ws.insert(".".to_string());
            }

            let key = (
                direct_parent.clone(),
                finding.ecosystem.clone(),
                finding.canonical_package.clone(),
            );
            let entry = grouped.entry(key).or_insert_with(|| DirectParentRemediation {
                direct_parent: direct_parent.clone(),
                target_package: finding.canonical_package.clone(),
                ecosystem: finding.ecosystem.clone(),
                current_versions: vec![],
                advisory_ids: vec![],
                candidates: vec![],
                peer_constraints: vec![],
                runtime_notes: vec![],
                touched_workspaces: vec![],
                regression_areas: vec![],
                upstream_links: vec![],
                is_estimate: true,
                recommended_parent_release: None,
            });

            for v in &finding.affected_versions {
                if !entry.current_versions.contains(v) {
                    entry.current_versions.push(v.clone());
                }
            }
            if !entry.advisory_ids.contains(&finding.advisory_id) {
                entry.advisory_ids.push(finding.advisory_id.clone());
            }
            for ws in touched_ws {
                if !entry.touched_workspaces.contains(&ws) {
                    entry.touched_workspaces.push(ws);
                }
            }
            for pc in peer_constraints {
                if !entry.peer_constraints.contains(&pc) {
                    entry.peer_constraints.push(pc);
                }
            }
            for rn in runtime_notes {
                if !entry.runtime_notes.contains(&rn) {
                    entry.runtime_notes.push(rn);
                }
            }
            for ra in regression_areas {
                if !entry.regression_areas.contains(&ra) {
                    entry.regression_areas.push(ra);
                }
            }
            for url in &upstream_links {
                if !entry.upstream_links.contains(url) {
                    entry.upstream_links.push(url.clone());
                }
            }

            if fixed_versions.is_empty() {
                if !entry.candidates.iter().any(|c| c.change_kind == ChangeKind::UpstreamNoFix) {
                    entry.candidates.push(UpgradeCandidate {
                        target_version: "none".to_string(),
                        is_major: false,
                        change_kind: ChangeKind::UpstreamNoFix,
                        blockers: vec![],
                        recheck_status: CandidateRecheckStatus::Unavailable {
                            reason: "No fixed version established by this advisory source.".to_string(),
                        },
                    });
                }
            } else {
                for cand in &fixed_versions {
                    if entry.candidates.iter().any(|c| c.target_version == *cand) {
                        continue;
                    }
                    let major = is_major_bump(&finding.affected_versions, cand);
                    let mut blockers = Vec::new();
                    let mut all_allow = !path_edges.is_empty();
                    for edge in &path_edges {
                        let parent_name = occ_by_id
                            .get(edge.parent_id.as_str())
                            .map(|o| o.canonical_name.as_str())
                            .unwrap_or(&direct_parent);
                        let allowed = range_allows_version(&finding.ecosystem, &edge.requested_range, cand);
                        if allowed != Some(true) {
                            all_allow = false;
                            blockers.push(BlockingConstraint {
                                parent_package: parent_name.to_string(),
                                requested_range: edge.requested_range.clone(),
                                reason: if allowed.is_none() {
                                    "Unsupported range syntax. Confirm compatibility with the package manager.".into()
                                } else { format!(
                                    "Parent '{parent_name}' constrains {} to '{}', which excludes {cand}.",
                                    finding.canonical_package, edge.requested_range
                                ) },
                            });
                        }
                    }

                    let change_kind = if !blockers.is_empty() && !is_direct {
                        ChangeKind::ParentBlocked
                    } else if all_allow && !major {
                        ChangeKind::LockfileOnly
                    } else if major {
                        ChangeKind::ManifestMajor
                    } else {
                        ChangeKind::ManifestMinorOrPatch
                    };

                    let recheck_status = recheck_candidate(
                        &finding.ecosystem,
                        &finding.canonical_package,
                        cand,
                        &finding.advisory_id,
                        lookup,
                        consent,
                    );
                    if let CandidateRecheckStatus::Unavailable { reason } = &recheck_status {
                        if !unavailable_checks.contains(reason) {
                            unavailable_checks.push(reason.clone());
                        }
                    }

                    entry.candidates.push(UpgradeCandidate {
                        target_version: cand.clone(),
                        is_major: major,
                        change_kind,
                        blockers,
                        recheck_status,
                    });
                }
            }
        }
    }

    if grouped.is_empty() {
        assumptions.push("No affected findings require upgrade planning in this snapshot.".to_string());
    }

    UpgradePlan {
        project_key: report.scan.project_key.clone(),
        groups: grouped.into_values().collect(),
        assumptions,
        unavailable_checks,
        read_only_guarantee: "Upgrade plan is read-only; no project files or dependencies were modified.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::advisory::LookupError;
    use crate::model::{
        AdvisoryAffected, AdvisoryProvenance, AdvisoryRange, AdvisoryRangeEvent, AdvisoryReference,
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
