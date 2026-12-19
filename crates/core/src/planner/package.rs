use super::*;
use crate::Finding;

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
    pub advisory_ids: BTreeSet<String>,
}

/// A package can have several affected release lines, each with different evidence.
pub fn package_reviews(report: &ScanReport) -> Vec<PackageReview> {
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
                .map(|(current, advisory_ids)| ReleaseReview {
                    current: current.into(),
                    target: ranges
                        .as_ref()
                        .and_then(|rules| joint_target(current, &advisory_ids, rules)),
                    advisory_ids,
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
