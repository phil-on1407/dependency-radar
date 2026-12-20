use crate::{AiActionKind, AiEvidenceInput};
use philon_radar_core::{EvidenceState, ScanReport, SourceClassification};

pub fn finding_evidence(
    report: &ScanReport,
    finding_id: &str,
    version: &str,
    action: AiActionKind,
) -> Result<AiEvidenceInput, String> {
    let f = report
        .findings
        .iter()
        .find(|f| {
            f.id == finding_id
                && f.evidence_state == EvidenceState::Affected
                && f.affected_versions.iter().any(|v| v == version)
        })
        .ok_or("Select a confirmed finding.")?;
    if report.scan.is_sample
        || !report.occurrences.iter().any(|o| {
            f.affected_occurrence_ids.contains(&o.id)
                && o.ecosystem == f.ecosystem
                && o.canonical_name == f.canonical_package
                && o.version.exact_value() == Some(version)
                && o.source_classification == SourceClassification::PublicRegistry
        })
    {
        return Err("AI requires confirmed public package evidence.".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    for related in report.findings.iter().filter(|item| {
        item.ecosystem == f.ecosystem
            && item.canonical_package == f.canonical_package
            && item.evidence_state == EvidenceState::Affected
            && item.affected_versions.iter().any(|v| v == version)
    }) {
        ids.insert(related.advisory_id.clone());
        ids.extend(
            related
                .aliases
                .iter()
                .filter(|id| id.starts_with("CVE-"))
                .cloned(),
        );
    }
    if !ids
        .iter()
        .all(|id| id.len() <= 128 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    {
        return Err("Unsupported advisory identifier.".into());
    }
    let scope = f
        .affected_paths
        .iter()
        .filter(|path| {
            path.occurrence_ids.last().is_some_and(|id| {
                report
                    .occurrences
                    .iter()
                    .any(|o| &o.id == id && o.version.exact_value() == Some(version))
            })
        })
        .map(|p| format!("{:?}", p.effective_scope))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(", ");
    Ok(AiEvidenceInput {
        action: action.slug().to_string(),
        ecosystem: f.ecosystem.clone(),
        public_package: f.canonical_package.clone(),
        exact_version: version.to_string(),
        evidence_ids: ids.into_iter().collect(),
        advisory_summaries: vec![],
        patch_candidates: vec![],
        abstract_scope: scope,
        known_unknowns: vec!["Runtime reachability and deployment are unverified.".into()],
        approved_sources: vec![],
        has_usage_evidence: false,
        has_release_notes: false,
    })
}
