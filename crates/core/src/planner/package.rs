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
            for f in findings {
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
            let releases = versions
                .into_iter()
                .map(|(current, advisory_ids)| ReleaseReview {
                    current: current.into(),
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
