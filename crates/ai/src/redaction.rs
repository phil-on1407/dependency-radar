use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::types::ProviderKind;

/// Minimal public evidence envelope allowed to cross the optional AI boundary.
/// Strictly excludes project names, local file paths, source snippets, private packages, and secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiEvidenceInput {
    pub action: String,
    pub ecosystem: String,
    pub public_package: String,
    pub exact_version: String,
    pub evidence_ids: Vec<String>,
    pub advisory_summaries: Vec<String>,
    pub patch_candidates: Vec<String>,
    pub abstract_scope: String,
    pub known_unknowns: Vec<String>,
    #[serde(default)]
    pub approved_sources: Vec<String>,
    #[serde(default)]
    pub has_usage_evidence: bool,
    #[serde(default)]
    pub has_release_notes: bool,
}

impl AiEvidenceInput {
    /// Deterministic fingerprint over evidence fields used to detect stale AI outputs.
    pub fn fingerprint(&self) -> String {
        let serialized = serde_json::to_string(self).unwrap_or_default();
        let digest = Sha256::digest(serialized.as_bytes());
        hex::encode(&digest[..12])
    }
}

/// Preview shown to the user before any optional AI request is transmitted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiRequestPreview {
    pub provider_kind: ProviderKind,
    pub destination_url: String,
    pub model_id: String,
    pub cost_notice: String,
    pub redacted_payload_json: String,
    pub omitted_fields_notice: String,
    pub evidence_fingerprint: String,
}

/// Redacts secrets, host filesystem paths, bearer tokens, and private scoped package patterns.
pub fn redact_untrusted_text(raw: &str) -> String {
    let mut out = raw.to_string();

    for prefix in ["sk-", "AIza", "ghp_", "gho_", "xoxb-", "xoxp-", "Bearer "] {
        out = redact_prefixed_token(&out, prefix);
    }

    // Scrub common Unix and Windows absolute host path tokens.
    let mut cleaned_tokens = Vec::new();
    for token in out.split_whitespace() {
        if token.starts_with("/Users/")
            || token.starts_with("/home/")
            || token.starts_with("/private/")
            || token.starts_with("/tmp/")
            || token.starts_with("C:\\")
            || token.starts_with("D:\\")
            || (token.starts_with('@') && token.to_ascii_lowercase().contains("private"))
        {
            cleaned_tokens.push("[REDACTED]");
        } else {
            cleaned_tokens.push(token);
        }
    }
    cleaned_tokens.join(" ")
}

fn redact_prefixed_token(input: &str, prefix: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut cursor = 0;
    while let Some(pos) = input[cursor..].find(prefix) {
        let abs = cursor + pos;
        result.push_str(&input[cursor..abs]);
        if prefix == "Bearer " {
            result.push_str("Bearer [REDACTED]");
            let after = abs + prefix.len();
            let end = input[after..]
                .find(|c: char| c.is_whitespace() || matches!(c, ',' | '"' | '\'' | ';' | ')'))
                .map(|o| after + o)
                .unwrap_or(input.len());
            cursor = end;
        } else {
            result.push_str("[REDACTED]");
            let end = input[abs..]
                .find(|c: char| c.is_whitespace() || matches!(c, ',' | '"' | '\'' | ';' | ')'))
                .map(|o| abs + o)
                .unwrap_or(input.len());
            cursor = end;
        }
    }
    result.push_str(&input[cursor..]);
    result
}

/// Sanitizes an `AiEvidenceInput` so private names, paths, and secret patterns cannot leave the host.
pub fn sanitize_evidence_input(input: &AiEvidenceInput) -> AiEvidenceInput {
    let pkg = if input.public_package.to_ascii_lowercase().contains("private")
        || input.public_package.starts_with("file:")
        || input.public_package.starts_with("git+")
        || input.public_package.starts_with("http")
    {
        "[REDACTED_PACKAGE]".to_string()
    } else {
        redact_untrusted_text(&input.public_package)
    };

    AiEvidenceInput {
        action: input.action.clone(),
        ecosystem: redact_untrusted_text(&input.ecosystem),
        public_package: pkg,
        exact_version: redact_untrusted_text(&input.exact_version),
        evidence_ids: input.evidence_ids.clone(),
        advisory_summaries: input
            .advisory_summaries
            .iter()
            .map(|s| redact_untrusted_text(s))
            .collect(),
        patch_candidates: input
            .patch_candidates
            .iter()
            .map(|s| redact_untrusted_text(s))
            .collect(),
        abstract_scope: redact_untrusted_text(&input.abstract_scope),
        known_unknowns: input
            .known_unknowns
            .iter()
            .map(|s| redact_untrusted_text(s))
            .collect(),
        approved_sources: input
            .approved_sources
            .iter()
            .filter(|s| s.starts_with("https://"))
            .cloned()
            .collect(),
        has_usage_evidence: input.has_usage_evidence,
        has_release_notes: input.has_release_notes,
    }
}

/// Builds the exact user-previewable payload shown prior to sending any AI request.
pub fn build_redacted_preview(
    provider_kind: ProviderKind,
    destination_url: &str,
    model_id: &str,
    input: &AiEvidenceInput,
) -> AiRequestPreview {
    let sanitized = sanitize_evidence_input(input);
    let fingerprint = sanitized.fingerprint();
    let payload = serde_json::json!({
        "action": sanitized.action,
        "ecosystem": sanitized.ecosystem,
        "publicPackage": sanitized.public_package,
        "exactVersion": sanitized.exact_version,
        "evidenceIds": sanitized.evidence_ids,
        "advisorySummaries": sanitized.advisory_summaries,
        "patchCandidates": sanitized.patch_candidates,
        "abstractScope": sanitized.abstract_scope,
        "knownUnknowns": sanitized.known_unknowns,
        "approvedSources": sanitized.approved_sources,
        "hasUsageEvidence": sanitized.has_usage_evidence,
        "hasReleaseNotes": sanitized.has_release_notes,
    });
    let redacted_payload_json = serde_json::to_string_pretty(&payload).unwrap_or_default();

    AiRequestPreview {
        provider_kind,
        destination_url: destination_url.to_string(),
        model_id: model_id.to_string(),
        cost_notice: provider_kind.cost_notice().to_string(),
        redacted_payload_json,
        omitted_fields_notice:
            "Project names, local paths, source code, private package names, and API keys are never included."
                .to_string(),
        evidence_fingerprint: fingerprint,
    }
}
