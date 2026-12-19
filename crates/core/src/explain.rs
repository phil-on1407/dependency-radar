use serde::{Deserialize, Serialize};

use crate::model::{
    Advisory, CoverageSummary, EvidenceState, Finding, LocalInstallationState, Occurrence,
    SeverityValue,
};

/// Safe deterministic English risk explanation generated without any AI model or network access.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RiskExplanation {
    pub primary_id: String,
    pub is_non_cve: bool,
    pub headline: String,
    pub evidence_summary: String,
    pub severity_vs_use_note: String,
    pub affected_range: String,
    pub conditions: String,
    pub affected_process: String,
    pub remaining_unknowns: Vec<String>,
    pub dated_intelligence: Vec<String>,
    pub next_review_action: String,
    pub validated_references: Vec<String>,
    pub local_only_equivalent_note: String,
}

/// Keeps strictly `https://` reference URLs without embedded credentials or control characters.
pub fn filter_safe_https_references(urls: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for raw in urls {
        let trimmed = raw.trim();
        if !trimmed.starts_with("https://") {
            continue;
        }
        if trimmed.contains('\n') || trimmed.contains('\r') || trimmed.contains('\0') {
            continue;
        }
        let after_scheme = &trimmed["https://".len()..];
        let authority = after_scheme.split('/').next().unwrap_or("");
        if authority.is_empty() || authority.contains('@') || authority.contains(' ') {
            continue;
        }
        if !out.iter().any(|u| u == trimmed) {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn format_affected_range(advisory: Option<&Advisory>) -> String {
    let Some(adv) = advisory else {
        return "Affected range unavailable (advisory detail record missing).".to_string();
    };
    let mut parts = Vec::new();
    for aff in &adv.affected {
        for range in &aff.ranges {
            let mut intro = None;
            let mut fixed = None;
            let mut last = None;
            for ev in &range.events {
                if let Some(i) = &ev.introduced {
                    intro = Some(i.as_str());
                }
                if let Some(f) = &ev.fixed {
                    fixed = Some(f.as_str());
                }
                if let Some(l) = &ev.last_affected {
                    last = Some(l.as_str());
                }
            }
            if let Some(f) = fixed {
                parts.push(format!("{}: >= {}, < {f}", range.range_type, intro.unwrap_or("0")));
            } else if let Some(l) = last {
                parts.push(format!("{}: >= {}, <= {l}", range.range_type, intro.unwrap_or("0")));
            } else if let Some(i) = intro {
                parts.push(format!("{}: >= {i} (no fixed version recorded)", range.range_type));
            }
        }
    }
    if parts.is_empty() {
        "Affected version bounds were not specified by this source.".to_string()
    } else {
        parts.join("; ")
    }
}

/// Generates a deterministic, non-AI English risk explanation separating severity from observed use.
pub fn build_risk_explanation(
    finding: &Finding,
    advisory: Option<&Advisory>,
    occurrence: Option<&Occurrence>,
    coverage: &CoverageSummary,
    dated_intel: &[String],
) -> RiskExplanation {
    let has_cve = finding.advisory_id.to_ascii_uppercase().starts_with("CVE-")
        || finding.aliases.iter().any(|a| a.to_ascii_uppercase().starts_with("CVE-"));
    let primary_id = finding.advisory_id.clone();

    let severity_text = match &finding.severity {
        SeverityValue::Known { scheme, score, label } => match (score, label) {
            (Some(sc), Some(lb)) => format!("{scheme} {sc:.1} ({lb})"),
            (Some(sc), None) => format!("{scheme} {sc:.1}"),
            (None, Some(lb)) => format!("{scheme} ({lb})"),
            (None, None) => format!("{scheme} (score unavailable)"),
        },
        SeverityValue::Unavailable { reason } => format!("Severity unavailable ({reason})"),
    };

    let headline = match finding.evidence_state {
        EvidenceState::Affected => format!(
            "{} matches {} ({severity_text}) in the lockfile.",
            finding.canonical_package, primary_id
        ),
        EvidenceState::Unverified => format!(
            "{} could not be verified for {} — coverage is incomplete.",
            finding.canonical_package, primary_id
        ),
        EvidenceState::CleanVerified => format!(
            "No matching version for {} in checked {} entries.",
            primary_id, finding.canonical_package
        ),
        EvidenceState::NotRequested => format!(
            "{} was not checked against advisory data (local-only mode).",
            finding.canonical_package
        ),
        EvidenceState::Unknown => format!(
            "Evidence status for {} ({}) is unknown.",
            finding.canonical_package, primary_id
        ),
    };

    let obs_note = match finding.local_installation_state {
        LocalInstallationState::NotChecked => {
            "Installed local copies have not been checked (lockfile-only evidence)."
        }
        LocalInstallationState::MatchesLockfile => {
            "Checked local installation matched the lockfile version."
        }
        LocalInstallationState::DriftDetected => {
            "Installed local copy differs from the lockfile version; inspect drift separately."
        }
        LocalInstallationState::Missing => {
            "Expected package folder was not found in the local installation."
        }
        LocalInstallationState::Unknown => {
            "Local installation state is unknown."
        }
    };

    let evidence_summary = if let Some(occ) = occurrence {
        let ver = occ.version.exact_value().unwrap_or("unresolved");
        format!(
            "Lockfile resolves {} to {ver} in workspace '{}'. {obs_note}",
            occ.canonical_name, occ.workspace
        )
    } else {
        format!(
            "{} affected path(s) and {} unknown path(s) recorded for {}. {obs_note}",
            finding.affected_paths.len(),
            finding.unknown_paths.len(),
            finding.canonical_package
        )
    };

    let severity_vs_use_note = "Source severity rates theoretical impact only. Lockfile presence or version mismatch does NOT prove runtime reachability, active exploitation, or machine compromise.".to_string();

    let mut remaining_unknowns = finding.unknowns.clone();
    if !coverage.complete {
        remaining_unknowns.push(format!(
            "Scan coverage is incomplete ({} of {} lookup key(s) checked).",
            coverage.checked_count, coverage.denominator
        ));
    }
    if finding.local_installation_state == LocalInstallationState::NotChecked {
        remaining_unknowns.push("Installed node_modules copy was not inspected.".to_string());
    }
    remaining_unknowns.push("Runtime call-path reachability has not been established.".to_string());

    let raw_urls: Vec<String> = advisory
        .map(|a| a.references.iter().map(|r| r.url.clone()).collect())
        .unwrap_or_default();
    let validated_references = filter_safe_https_references(&raw_urls);

    let next_review_action = match finding.evidence_state {
        EvidenceState::Unverified => {
            "Retry the incomplete advisory lookup before changing or closing this finding.".to_string()
        }
        EvidenceState::NotRequested => {
            "Import an offline advisory dataset or review an approved online source before assessing risk.".to_string()
        }
        EvidenceState::Affected if finding.patch_candidates.is_empty() => {
            "No verified patch candidate is recorded; review the upstream advisory and check whether the affected feature is used.".to_string()
        }
        EvidenceState::Affected => {
            "Review the direct parent path in Upgrade plan and verify the next lockfile snapshot after updating.".to_string()
        }
        _ => "Continue monitoring source freshness and verify installed copies if needed.".to_string(),
    };

    RiskExplanation {
        primary_id,
        is_non_cve: !has_cve,
        headline,
        evidence_summary,
        severity_vs_use_note,
        affected_range: format_affected_range(advisory),
        conditions: "Check whether your application invokes the affected API with untrusted input.".to_string(),
        affected_process: if finding.affected_paths.iter().any(|p| matches!(p.effective_scope, crate::model::EdgeKind::Runtime)) {
            "Included in at least one Runtime dependency path.".to_string()
        } else {
            "Seen in Dev / CI or non-runtime paths only in this lockfile.".to_string()
        },
        remaining_unknowns,
        dated_intelligence: dated_intel.to_vec(),
        next_review_action,
        validated_references,
        local_only_equivalent_note: "Generated locally by deterministic rules with zero AI or outbound calls.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        AdvisoryAffected, AdvisoryProvenance, AdvisoryRange, AdvisoryRangeEvent, AdvisoryReference,
        ReviewStatus, SourceFreshness,
    };

    fn cov(complete: bool) -> CoverageSummary {
        CoverageSummary {
            scope_description: "npm".to_string(),
            denominator: 2,
            checked_count: if complete { 2 } else { 1 },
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

    #[test]
    fn handles_non_cve_locked_only_drift_insufficient_evidence_and_filters_unsafe_urls() {
        let finding = Finding {
            id: "f1".to_string(),
            project_key: "p".to_string(),
            ecosystem: "npm".to_string(),
            canonical_package: "pkg-x".to_string(),
            advisory_id: "RUSTSEC-2025-0001".to_string(),
            aliases: vec![],
            affected_versions: vec!["1.0.0".to_string()],
            affected_occurrence_ids: vec![],
            affected_paths: vec![],
            unknown_paths: vec![],
            path_count_is_lower_bound: false,
            evidence_state: EvidenceState::Unverified,
            severity: SeverityValue::Unavailable {
                reason: "source missing score".to_string(),
            },
            patch_candidates: vec![],
            unknowns: vec!["lookup timed out".to_string()],
            review_status: ReviewStatus::Open,
            local_installation_state: LocalInstallationState::DriftDetected,
        };
        let adv = Advisory {
            id: "RUSTSEC-2025-0001".to_string(),
            source: "osv".to_string(),
            aliases: vec![],
            modified: None,
            withdrawn: None,
            summary: "<script>alert('xss')</script>".to_string(),
            affected: vec![AdvisoryAffected {
                ecosystem: "crates.io".to_string(),
                package_name: "pkg-x".to_string(),
                ranges: vec![AdvisoryRange {
                    range_type: "SEMVER".to_string(),
                    events: vec![
                        AdvisoryRangeEvent { introduced: Some("0".to_string()), fixed: None, last_affected: None },
                        AdvisoryRangeEvent { introduced: None, fixed: Some("1.0.1".to_string()), last_affected: None },
                    ],
                }],
            }],
            severities: vec![],
            references: vec![
                AdvisoryReference { ref_type: "ADVISORY".to_string(), url: "https://rustsec.org/advisories/RUSTSEC-2025-0001".to_string() },
                AdvisoryReference { ref_type: "EVIL".to_string(), url: "javascript:alert(1)".to_string() },
                AdvisoryReference { ref_type: "INSECURE".to_string(), url: "http://example.com/a".to_string() },
                AdvisoryReference { ref_type: "CREDS".to_string(), url: "https://user:pass@example.com/a".to_string() },
            ],
            provenance: AdvisoryProvenance {
                source_id: "osv".to_string(),
                revision: "1".to_string(),
                is_sample: false,
                freshness: SourceFreshness::Fresh,
            },
        };

        let exp = build_risk_explanation(&finding, Some(&adv), None, &cov(false), &["EPSS 0.12 (2026-12-01)".to_string()]);
        assert!(exp.is_non_cve);
        assert_eq!(exp.primary_id, "RUSTSEC-2025-0001");
        assert!(exp.severity_vs_use_note.contains("does NOT prove runtime reachability"));
        assert!(exp.evidence_summary.contains("differs from the lockfile"));
        assert!(exp.remaining_unknowns.iter().any(|u| u.contains("incomplete")));
        assert_eq!(exp.validated_references, vec!["https://rustsec.org/advisories/RUSTSEC-2025-0001"]);
        assert!(exp.local_only_equivalent_note.contains("zero AI or outbound calls"));
    }
}
