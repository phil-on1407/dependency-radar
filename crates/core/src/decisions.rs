use serde::{Deserialize, Serialize};

use crate::model::{EvidenceState, Finding};

/// Local-only human review status. Strictly separate from technical `EvidenceState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewDecisionStatus {
    AcceptedRisk,
    Mitigated,
    Deferred,
    NotApplicableNote,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewDecisionScope {
    pub project_key: String,
    pub workspace: String,
    pub ecosystem: String,
    pub canonical_package: String,
    pub package_version: String,
    pub advisory_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewDecision {
    pub decision_id: String,
    pub scope: ReviewDecisionScope,
    pub status: ReviewDecisionStatus,
    pub reason: String,
    pub owner: String,
    pub created_at: String,
    pub expires_at: Option<String>,
    pub revoked_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionAuditEntry {
    pub decision_id: String,
    pub action: String,
    pub actor: String,
    pub timestamp: String,
    pub redacted_note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectiveDecisionState {
    Active,
    Expired,
    Revoked,
    VersionMismatch,
    ScopeMismatch,
    AliasConflict,
}

/// Evaluates whether a local review decision applies to `finding` in `workspace` at `now_iso`.
/// NEVER modifies technical `EvidenceState` (an accepted risk remains technically `Affected`).
pub fn evaluate_decision(
    decision: &ReviewDecision,
    finding: &Finding,
    workspace: &str,
    now_iso: &str,
) -> EffectiveDecisionState {
    if decision.revoked_at.is_some() {
        return EffectiveDecisionState::Revoked;
    }
    if decision.scope.project_key != finding.project_key
        || decision.scope.workspace != workspace
        || !decision.scope.ecosystem.eq_ignore_ascii_case(&finding.ecosystem)
        || !decision
            .scope
            .canonical_package
            .eq_ignore_ascii_case(&finding.canonical_package)
    {
        return EffectiveDecisionState::ScopeMismatch;
    }
    if decision.scope.advisory_id != finding.advisory_id {
        if finding.aliases.iter().any(|a| a == &decision.scope.advisory_id) {
            return EffectiveDecisionState::AliasConflict;
        }
        return EffectiveDecisionState::ScopeMismatch;
    }
    if !finding
        .affected_versions
        .iter()
        .any(|v| v == &decision.scope.package_version)
    {
        return EffectiveDecisionState::VersionMismatch;
    }
    if let Some(exp) = &decision.expires_at {
        let current = chrono::DateTime::parse_from_rfc3339(now_iso);
        let expiry = chrono::DateTime::parse_from_rfc3339(exp);
        if !matches!((current,expiry),(Ok(now),Ok(until)) if now < until) {
            return EffectiveDecisionState::Expired;
        }
    }
    EffectiveDecisionState::Active
}

/// Scrubs absolute host paths and common token prefixes from local audit log notes.
pub fn redact_audit_note(input: &str) -> String {
    let mut out = String::new();
    for word in input.split_whitespace() {
        if word.starts_with("/Users/")
            || word.starts_with("/home/")
            || word.starts_with("C:\\")
            || word.starts_with("sk-")
            || word.starts_with("ghp_")
            || word.starts_with("AIza")
            || word.starts_with("AKIA")
        {
            out.push_str("[REDACTED]");
        } else {
            out.push_str(word);
        }
        out.push(' ');
    }
    out.trim_end().to_string()
}

/// Confirms a review decision never alters the technical finding state.
pub fn effective_technical_state(finding: &Finding, _decision: Option<&ReviewDecision>) -> EvidenceState {
    finding.evidence_state
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{LocalInstallationState, ReviewStatus, SeverityValue};

    fn sample_finding(version: &str, adv: &str, aliases: Vec<&str>) -> Finding {
        Finding {
            id: "f1".to_string(),
            project_key: "proj_1".to_string(),
            ecosystem: "npm".to_string(),
            canonical_package: "lodash".to_string(),
            advisory_id: adv.to_string(),
            aliases: aliases.into_iter().map(str::to_string).collect(),
            affected_versions: vec![version.to_string()],
            affected_occurrence_ids: vec![],
            affected_paths: vec![],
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
    fn enforces_scope_version_expiry_revocation_alias_conflict_and_preserves_technical_status() {
        let decision = ReviewDecision {
            decision_id: "dec_1".to_string(),
            scope: ReviewDecisionScope {
                project_key: "proj_1".to_string(),
                workspace: "apps/web".to_string(),
                ecosystem: "npm".to_string(),
                canonical_package: "lodash".to_string(),
                package_version: "4.17.20".to_string(),
                advisory_id: "GHSA-35jh-r3h4-6jhm".to_string(),
            },
            status: ReviewDecisionStatus::AcceptedRisk,
            reason: "Reviewed by /Users/alice/secret with sk-test123".to_string(),
            owner: "alice".to_string(),
            created_at: "2026-12-01T00:00:00Z".to_string(),
            expires_at: Some("2026-12-15T00:00:00Z".to_string()),
            revoked_at: None,
        };

        let f = sample_finding("4.17.20", "GHSA-35jh-r3h4-6jhm", vec!["CVE-2021-23337"]);
        assert_eq!(
            evaluate_decision(&decision, &f, "apps/web", "2026-12-10T00:00:00Z"),
            EffectiveDecisionState::Active
        );
        // AcceptedRisk NEVER turns Affected into CleanVerified.
        assert_eq!(effective_technical_state(&f, Some(&decision)), EvidenceState::Affected);

        // Expired after expires_at.
        assert_eq!(
            evaluate_decision(&decision, &f, "apps/web", "2026-12-20T00:00:00Z"),
            EffectiveDecisionState::Expired
        );
        // Unrelated workspace does NOT inherit decision.
        assert_eq!(
            evaluate_decision(&decision, &f, "apps/api", "2026-12-10T00:00:00Z"),
            EffectiveDecisionState::ScopeMismatch
        );
        // Changed version invalidates decision.
        let f_new_ver = sample_finding("4.17.19", "GHSA-35jh-r3h4-6jhm", vec![]);
        assert_eq!(
            evaluate_decision(&decision, &f_new_ver, "apps/web", "2026-12-10T00:00:00Z"),
            EffectiveDecisionState::VersionMismatch
        );
        // Alias conflict is surfaced explicitly rather than silently muting.
        let f_alias = sample_finding("4.17.20", "CVE-2021-23337", vec!["GHSA-35jh-r3h4-6jhm"]);
        assert_eq!(
            evaluate_decision(&decision, &f_alias, "apps/web", "2026-12-10T00:00:00Z"),
            EffectiveDecisionState::AliasConflict
        );
        // Revoked decision stops applying.
        let mut rev = decision.clone();
        rev.revoked_at = Some("2026-12-11T00:00:00Z".to_string());
        assert_eq!(
            evaluate_decision(&rev, &f, "apps/web", "2026-12-12T00:00:00Z"),
            EffectiveDecisionState::Revoked
        );

        let scrubbed = redact_audit_note(&decision.reason);
        assert!(!scrubbed.contains("/Users/alice"));
        assert!(!scrubbed.contains("sk-test123"));
        assert!(scrubbed.contains("[REDACTED]"));

        // Verify OutboundPreview JSON schema contains zero exception/decision fields.
        let preview_json = serde_json::to_string(&crate::consent::OutboundPreview {
            destination: crate::consent::OSV_API_DESTINATION.to_string(),
            candidate_public_keys: vec![],
            approved_keys: vec![],
            unseen_public_keys: vec![],
            excluded_entries: vec![],
        })
        .unwrap();
        assert!(!preview_json.contains("decision"));
        assert!(!preview_json.contains("accepted_risk"));
    }
}
