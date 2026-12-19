use super::*;
use crate::{EdgeConfidence, Finding, SourceClassification};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Compatibility {
    Allowed,
    Unknown,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParentCheck {
    pub parent: String,
    pub range: String,
    pub kind: EdgeKind,
    pub file: String,
    pub workspace: String,
    pub status: Compatibility,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageReview {
    pub ecosystem: String,
    pub package: String,
    pub advisory_ids: BTreeSet<String>,
    pub cves: BTreeSet<String>,
    pub releases: Vec<ReleaseReview>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseReview {
    pub current: String,
    pub target: Option<String>,
    pub parents: BTreeSet<ParentCheck>,
    pub compatibility: Compatibility,
    pub public: bool,
    pub major: bool,
    pub advisory_ids: BTreeSet<String>,
}

/// A package can have several affected release lines, each with different evidence.
pub fn package_reviews(report: &ScanReport) -> Vec<PackageReview> {
    let mut incoming: BTreeMap<&str, Vec<&DependencyEdge>> = BTreeMap::new();
    for edge in &report.edges {
        if let EdgeTarget::Occurrence { id } = &edge.target {
            incoming.entry(id).or_default().push(edge);
        }
    }
    let occurrences: BTreeMap<_, _> = report
        .occurrences
        .iter()
        .map(|o| (o.id.as_str(), o))
        .collect();
    let mut groups: BTreeMap<(&str, &str), Vec<&Finding>> = BTreeMap::new();
    for f in &report.findings {
        if matches!(
            f.evidence_state,
            EvidenceState::Affected | EvidenceState::Unverified
        ) {
            groups
                .entry((&f.ecosystem, &f.canonical_package))
                .or_default()
                .push(f);
        }
    }
    groups
        .into_iter()
        .map(|((ecosystem, package), findings)| {
            let mut versions: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
            let mut cves = BTreeSet::new();
            let mut advisory_ids = BTreeSet::new();
            for f in &findings {
                advisory_ids.insert(f.advisory_id.clone());
                cves.extend(
                    std::iter::once(&f.advisory_id)
                        .chain(&f.aliases)
                        .filter(|id| id.starts_with("CVE-"))
                        .cloned(),
                );
                for version in &f.affected_versions {
                    versions
                        .entry(version)
                        .or_default()
                        .insert(f.advisory_id.clone());
                }
            }
            let ranges = intervals(report, ecosystem, package, &findings);
            let releases = versions
                .into_iter()
                .map(|(current, advisory_ids)| {
                    let target = ranges
                        .as_ref()
                        .and_then(|rules| joint_target(current, &advisory_ids, rules));
                    let major = target
                        .as_ref()
                        .is_some_and(|v| is_major_bump(&[current.into()], v));
                    let mut parents = BTreeSet::new();
                    let mut public = false;
                    let mut incomplete = false;
                    let mut visited = BTreeSet::new();
                    for finding in findings
                        .iter()
                        .filter(|f| advisory_ids.contains(&f.advisory_id))
                    {
                        incomplete |= finding.path_count_is_lower_bound
                            || finding.affected_paths.is_empty()
                            || !finding.unknown_paths.is_empty()
                            || finding.affected_paths.iter().any(|p| p.truncated);
                        for id in &finding.affected_occurrence_ids {
                            if !visited.insert(id) {
                                continue;
                            }
                            let Some(leaf) = occurrences.get(id.as_str()) else {
                                incomplete = true;
                                continue;
                            };
                            if leaf.version.exact_value() != Some(current) {
                                continue;
                            }
                            if leaf.ecosystem != ecosystem
                                || leaf.canonical_name != package
                                || leaf.source_classification
                                    != SourceClassification::PublicRegistry
                            {
                                incomplete = true;
                                continue;
                            }
                            public = true;
                            let Some(edges) = incoming.get(id.as_str()) else {
                                incomplete = true;
                                continue;
                            };
                            for edge in edges {
                                let Some(parent) = occurrences.get(edge.parent_id.as_str()) else {
                                    incomplete = true;
                                    continue;
                                };
                                let status = match target.as_ref().and_then(|v| {
                                    range_allows_version(ecosystem, &edge.requested_range, v)
                                }) {
                                    _ if edge.confidence != EdgeConfidence::Exact => {
                                        Compatibility::Unknown
                                    }
                                    Some(true) => Compatibility::Allowed,
                                    Some(false) => Compatibility::Blocked,
                                    None => Compatibility::Unknown,
                                };
                                parents.insert(ParentCheck {
                                    parent: parent.canonical_name.clone(),
                                    range: edge.requested_range.clone(),
                                    kind: edge.kind,
                                    file: edge.source_location.file.clone(),
                                    workspace: leaf.workspace.clone(),
                                    status,
                                });
                            }
                        }
                    }
                    let initial = if incomplete || parents.is_empty() {
                        Compatibility::Unknown
                    } else {
                        Compatibility::Allowed
                    };
                    let compatibility = parents
                        .iter()
                        .map(|p| p.status)
                        .fold(initial, std::cmp::max);
                    ReleaseReview {
                        current: current.into(),
                        target,
                        major,
                        advisory_ids,
                        parents,
                        compatibility,
                        public,
                    }
                })
                .collect();
            PackageReview {
                ecosystem: ecosystem.into(),
                package: package.into(),
                advisory_ids,
                cves,
                releases,
            }
        })
        .collect()
}

impl PackageReview {
    pub fn target_keys(&self) -> Vec<LookupKey> {
        self.releases
            .iter()
            .filter(|r| r.public)
            .filter_map(|r| r.target.as_ref())
            .map(|target| LookupKey::new(&self.ecosystem, &self.package, target))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    pub fn approved_targets(&self, reviewed: &[String]) -> Result<Vec<LookupKey>, String> {
        let keys = self.target_keys();
        if keys.is_empty()
            || !keys
                .iter()
                .map(LookupKey::formatted)
                .eq(reviewed.iter().cloned())
        {
            return Err("Review the exact public targets again.".into());
        }
        Ok(keys)
    }

    pub(super) fn targets_for(&self, versions: &[String]) -> Option<Vec<String>> {
        let targets: Option<BTreeSet<_>> = versions
            .iter()
            .map(|version| {
                self.releases
                    .iter()
                    .find(|release| &release.current == version)?
                    .target
                    .clone()
            })
            .collect();
        Some(targets?.into_iter().collect())
    }
}

struct Interval<'a> {
    id: &'a str,
    start: Option<Version>,
    fixed: Option<Version>,
    last: Option<Version>,
}

impl Interval<'_> {
    fn contains(&self, v: &Version) -> bool {
        self.start
            .as_ref()
            .is_none_or(|start| !v.cmp_precedence(start).is_lt())
            && self
                .fixed
                .as_ref()
                .is_none_or(|end| v.cmp_precedence(end).is_lt())
            && self
                .last
                .as_ref()
                .is_none_or(|end| !v.cmp_precedence(end).is_gt())
    }
}

// Unsupported, missing or contradictory evidence must not yield an upgrade.
fn intervals<'a>(
    report: &'a ScanReport,
    ecosystem: &str,
    package: &str,
    findings: &[&Finding],
) -> Option<Vec<Interval<'a>>> {
    if findings
        .iter()
        .any(|f| f.evidence_state != EvidenceState::Affected)
    {
        return None;
    }
    let mut rules = Vec::new();
    for advisory in report.advisories.iter().filter(|a| a.withdrawn.is_none()) {
        for affected in advisory
            .affected
            .iter()
            .filter(|a| a.ecosystem == ecosystem && a.package_name == package)
        {
            if affected.ranges.is_empty() {
                return None;
            }
            for range in &affected.ranges {
                if range.range_type != "SEMVER" || range.events.is_empty() {
                    return None;
                }
                let mut active = None;
                for e in &range.events {
                    match (&e.introduced, &e.fixed, &e.last_affected) {
                        (Some(v), None, None) if active.is_none() => {
                            let start = if v == "0" {
                                None
                            } else {
                                Some(parse_semver_loose(v)?)
                            };
                            active = Some(Interval {
                                id: &advisory.id,
                                start,
                                fixed: None,
                                last: None,
                            });
                        }
                        (None, Some(v), None) => {
                            let mut interval = active.take()?;
                            interval.fixed = Some(parse_semver_loose(v)?);
                            rules.push(interval);
                        }
                        (None, None, Some(v)) => {
                            let mut interval = active.take()?;
                            interval.last = Some(parse_semver_loose(v)?);
                            rules.push(interval);
                        }
                        _ => return None,
                    }
                }
                rules.extend(active);
            }
        }
    }
    if findings
        .iter()
        .any(|f| !rules.iter().any(|r| r.id == f.advisory_id))
    {
        return None;
    }
    Some(rules)
}

/// Move only along fixed events closing an interval that actually contains the
/// current candidate. A later release line unrelated to that interval is never guessed.
fn joint_target(current: &str, ids: &BTreeSet<String>, rules: &[Interval<'_>]) -> Option<String> {
    let mut version = parse_semver_loose(current)?;
    if ids
        .iter()
        .any(|id| !rules.iter().any(|r| r.id == id && r.contains(&version)))
    {
        return None;
    }
    for _ in 0..=rules.len().min(256) {
        let mut next = None;
        for rule in rules.iter().filter(|r| r.contains(&version)) {
            let fixed = rule.fixed.as_ref()?;
            if next.is_none_or(|prior| fixed.cmp_precedence(prior).is_gt()) {
                next = Some(fixed);
            }
        }
        let Some(fixed) = next else {
            return Some(version.to_string());
        };
        if !fixed.pre.is_empty() || !fixed.build.is_empty() {
            return None;
        }
        version = fixed.clone();
    }
    None
}
