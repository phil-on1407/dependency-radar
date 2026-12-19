use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::advisory::LookupKey;
use crate::model::{Occurrence, ResolvedVersion, SourceClassification};

pub const OSV_API_DESTINATION: &str = "https://api.osv.dev";
pub const CISA_KEV_DESTINATION: &str = "https://www.cisa.gov";
pub const FIRST_EPSS_DESTINATION: &str = "https://api.first.org";
pub const EPSS_CSV_DESTINATION: &str = "https://epss.empiricalsecurity.com";

pub const APPROVED_ADVISORY_DESTINATIONS: &[&str] = &[
    OSV_API_DESTINATION,
    CISA_KEV_DESTINATION,
    FIRST_EPSS_DESTINATION,
    EPSS_CSV_DESTINATION,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsentDuration {
    OneTime,
    Remembered,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConsentError {
    #[error("Outbound destination '{0}' is not in the approved advisory allowlist.")]
    DestinationNotAllowed(String),
    #[error("Consent destination must use HTTPS without embedded credentials or query strings.")]
    InvalidDestinationFormat,
}

/// Validates an outbound advisory origin strictly against the trusted backend allowlist.
pub fn validate_advisory_destination(destination: &str) -> Result<String, ConsentError> {
    let trimmed = destination.trim().trim_end_matches('/');
    if !trimmed.starts_with("https://")
        || trimmed.contains('@')
        || trimmed.contains('?')
        || trimmed.contains('#')
    {
        return Err(ConsentError::InvalidDestinationFormat);
    }
    if APPROVED_ADVISORY_DESTINATIONS.contains(&trimmed) {
        Ok(trimmed.to_string())
    } else {
        Err(ConsentError::DestinationNotAllowed(trimmed.to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectConsentPolicy {
    pub project_key: String,
    pub destination: String,
    pub duration: ConsentDuration,
    pub approved_keys: BTreeSet<String>,
    pub revoked: bool,
}

impl ProjectConsentPolicy {
    pub fn revoke(&mut self) {
        self.revoked = true;
        self.approved_keys.clear();
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcludedOutboundEntry {
    pub ecosystem: String,
    pub package_name: String,
    pub version: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboundPreview {
    pub destination: String,
    pub candidate_public_keys: Vec<String>,
    pub approved_keys: Vec<String>,
    pub unseen_public_keys: Vec<String>,
    pub excluded_entries: Vec<ExcludedOutboundEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundDecision {
    pub authorized_keys: Vec<LookupKey>,
    pub blocked_unseen_keys: Vec<String>,
    pub excluded_entries: Vec<ExcludedOutboundEntry>,
    pub revoked: bool,
}

fn classify_candidates(
    occurrences: &[Occurrence],
) -> (Vec<LookupKey>, Vec<ExcludedOutboundEntry>) {
    let mut public_seen = BTreeSet::new();
    let mut public_keys = Vec::new();
    let mut excluded_seen = BTreeSet::new();
    let mut excluded = Vec::new();

    for occ in occurrences {
        if occ.relative_locator.is_empty() {
            continue;
        }
        let ver_str = occ.version.exact_value().unwrap_or("unresolved");
        let formatted = format!("{}/{}@{ver_str}", occ.ecosystem, occ.canonical_name);

        match (&occ.source_classification, &occ.version) {
            (SourceClassification::PublicRegistry, ResolvedVersion::Exact { value }) => {
                if public_seen.insert(formatted) {
                    public_keys.push(LookupKey::new(&occ.ecosystem, &occ.canonical_name, value));
                }
            }
            (classification, ver) => {
                if excluded_seen.insert(formatted) {
                    let reason = match (classification, ver) {
                        (SourceClassification::PrivateOrInternal, _) => {
                            "Private or non-public registry source excluded.".to_string()
                        }
                        (SourceClassification::LocalPath, _) => {
                            "Local path/workspace dependency excluded.".to_string()
                        }
                        (SourceClassification::Git, _) => {
                            "Git dependency excluded.".to_string()
                        }
                        (_, ResolvedVersion::Unresolved { reason, .. }) => reason.clone(),
                        _ => "Unverified or ambiguous source excluded.".to_string(),
                    };
                    excluded.push(ExcludedOutboundEntry {
                        ecosystem: occ.ecosystem.clone(),
                        package_name: occ.canonical_name.clone(),
                        version: ver_str.to_string(),
                        reason,
                    });
                }
            }
        }
    }

    public_keys.sort();
    excluded.sort_by(|a, b| a.package_name.cmp(&b.package_name).then_with(|| a.version.cmp(&b.version)));
    (public_keys, excluded)
}

/// Builds a human-reviewable preview of exact public fields that would leave the device.
pub fn build_outbound_preview(
    destination: &str,
    occurrences: &[Occurrence],
    policy: Option<&ProjectConsentPolicy>,
) -> Result<OutboundPreview, ConsentError> {
    let valid_dest = validate_advisory_destination(destination)?;
    let (public_keys, excluded_entries) = classify_candidates(occurrences);

    let mut approved = Vec::new();
    let mut unseen = Vec::new();
    for key in &public_keys {
        let formatted = key.formatted();
        let is_approved = policy
            .filter(|p| !p.revoked && p.destination == valid_dest)
            .map(|p| p.approved_keys.contains(&formatted))
            .unwrap_or(false);
        if is_approved {
            approved.push(formatted);
        } else {
            unseen.push(formatted);
        }
    }

    Ok(OutboundPreview {
        destination: valid_dest,
        candidate_public_keys: public_keys.into_iter().map(|k| k.formatted()).collect(),
        approved_keys: approved,
        unseen_public_keys: unseen,
        excluded_entries,
    })
}

/// Strictly gates outbound advisory lookup keys inside the trusted backend.
/// Refuses private, unknown, local, git, revoked, and unseen/unapproved public keys.
pub fn authorize_outbound_keys(
    destination: &str,
    occurrences: &[Occurrence],
    policy: Option<&ProjectConsentPolicy>,
) -> Result<OutboundDecision, ConsentError> {
    let valid_dest = validate_advisory_destination(destination)?;
    let (public_keys, excluded_entries) = classify_candidates(occurrences);

    let Some(policy) = policy else {
        return Ok(OutboundDecision {
            authorized_keys: vec![],
            blocked_unseen_keys: public_keys.into_iter().map(|k| k.formatted()).collect(),
            excluded_entries,
            revoked: false,
        });
    };

    if policy.revoked || policy.destination != valid_dest {
        return Ok(OutboundDecision {
            authorized_keys: vec![],
            blocked_unseen_keys: public_keys.into_iter().map(|k| k.formatted()).collect(),
            excluded_entries,
            revoked: policy.revoked,
        });
    }

    let mut authorized = Vec::new();
    let mut blocked_unseen = Vec::new();
    for key in public_keys {
        let formatted = key.formatted();
        if policy.approved_keys.contains(&formatted) {
            authorized.push(key);
        } else {
            blocked_unseen.push(formatted);
        }
    }

    Ok(OutboundDecision {
        authorized_keys: authorized,
        blocked_unseen_keys: blocked_unseen,
        excluded_entries,
        revoked: false,
    })
}
