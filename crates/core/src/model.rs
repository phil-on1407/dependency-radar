use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

use crate::protocol::{ProtocolError, RelativeSourceLocation};

/// Shared basename allowlist for default and named PEP 751 lock files.
pub fn is_pylock_filename(name: &str) -> bool {
    name == "pylock.toml"
        || name
            .strip_prefix("pylock.")
            .and_then(|s| s.strip_suffix(".toml"))
            .is_some_and(|s| {
                !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
            })
}

/// Computes a deterministic portable identifier from logical components without host paths.
pub fn stable_id(prefix: &str, parts: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part.as_bytes());
        hasher.update(b"\0");
    }
    let digest = hex::encode(hasher.finalize());
    format!("{prefix}_{}", &digest[..16])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScanMode {
    DemoFixture,
    LocalOnly,
    OfflineIndex,
    AuthorizedOnline,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SourceFreshness {
    SyntheticFixture,
    Fresh,
    Stale,
    Unavailable,
    NotRequested,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SourceStatus {
    pub source_id: String,
    pub display_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    pub freshness: SourceFreshness,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    pub is_sample: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SourceClassification {
    PublicRegistry,
    PrivateOrInternal,
    LocalPath,
    Git,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResolvedVersion {
    Exact {
        value: String,
    },
    Unresolved {
        #[serde(skip_serializing_if = "Option::is_none")]
        constraint: Option<String>,
        reason: String,
    },
}

impl ResolvedVersion {
    pub fn exact_value(&self) -> Option<&str> {
        match self {
            Self::Exact { value } => Some(value.as_str()),
            Self::Unresolved { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LocalObservationStatus {
    Matched,
    Different,
    NotFoundInScope,
    Unreadable,
    Unchecked,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LocalObservation {
    pub installed_version: Option<String>,
    pub matches_lockfile: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<LocalObservationStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observed_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observed_lookup_key: Option<String>,
    pub observed_at: String,
    pub source_location: RelativeSourceLocation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Physical occurrence of a package within a scanned project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Occurrence {
    pub id: String,
    pub relative_locator: String,
    pub workspace: String,
    pub ecosystem: String,
    pub original_name: String,
    pub canonical_name: String,
    pub version: ResolvedVersion,
    pub source_classification: SourceClassification,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_platform: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observation: Option<LocalObservation>,
    pub is_dev: bool,
    pub is_optional: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    Runtime,
    Dev,
    Optional,
    Peer,
    Build,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EdgeConfidence {
    Exact,
    Inferred,
    Partial,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EdgeTarget {
    Occurrence { id: String },
    Unresolved { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DependencyEdge {
    pub parent_id: String,
    pub target: EdgeTarget,
    pub requested_name: String,
    pub requested_range: String,
    pub kind: EdgeKind,
    pub source_location: RelativeSourceLocation,
    pub confidence: EdgeConfidence,
}

/// Explicitly distinguishes known severity values from unavailable data (never null-to-zero).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SeverityValue {
    Known {
        scheme: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        score: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    Unavailable {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdvisoryRangeEvent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub introduced: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fixed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_affected: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdvisoryRange {
    #[serde(rename = "type")]
    pub range_type: String,
    pub events: Vec<AdvisoryRangeEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdvisoryAffected {
    pub ecosystem: String,
    pub package_name: String,
    pub ranges: Vec<AdvisoryRange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdvisoryReference {
    #[serde(rename = "type")]
    pub ref_type: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdvisoryProvenance {
    pub source_id: String,
    pub revision: String,
    pub is_sample: bool,
    pub freshness: SourceFreshness,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Advisory {
    pub id: String,
    pub source: String,
    pub aliases: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub withdrawn: Option<String>,
    pub summary: String,
    pub affected: Vec<AdvisoryAffected>,
    #[serde(deserialize_with = "crate::severity::read_all")]
    #[schemars(with = "Vec<SeverityValue>")]
    pub severities: Vec<SeverityValue>,
    pub references: Vec<AdvisoryReference>,
    pub provenance: AdvisoryProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LookupCoverageStatus {
    Checked,
    Excluded,
    Unsupported,
    Unresolved,
    Stale,
    Failed,
    NotRequested,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryCoverageEntry {
    pub query_key: String,
    pub ecosystem: String,
    pub package_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub status: LookupCoverageStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_known_evidence: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CoverageSummary {
    pub scope_description: String,
    pub denominator: u64,
    pub checked_count: u64,
    pub failed_count: u64,
    pub unresolved_count: u64,
    pub unsupported_count: u64,
    pub excluded_count: u64,
    pub stale_count: u64,
    pub not_requested_count: u64,
    pub complete: bool,
    pub entries: Vec<QueryCoverageEntry>,
    pub sources: Vec<SourceStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DependencyPath {
    pub route_id: String,
    pub direct_parent: String,
    pub effective_scope: EdgeKind,
    pub steps: Vec<String>,
    pub occurrence_ids: Vec<String>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceState {
    Affected,
    CleanVerified,
    Unverified,
    NotRequested,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    Open,
    Investigating,
    AcceptedRisk,
    Deferred,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LocalInstallationState {
    NotChecked,
    MatchesLockfile,
    DriftDetected,
    Missing,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PatchCandidate {
    pub direct_parent: String,
    pub package_name: String,
    pub target_version: String,
    pub is_estimate: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: String,
    pub project_key: String,
    pub ecosystem: String,
    pub canonical_package: String,
    pub advisory_id: String,
    pub aliases: Vec<String>,
    pub affected_versions: Vec<String>,
    pub affected_occurrence_ids: Vec<String>,
    pub affected_paths: Vec<DependencyPath>,
    pub unknown_paths: Vec<DependencyPath>,
    pub path_count_is_lower_bound: bool,
    pub evidence_state: EvidenceState,
    #[serde(deserialize_with = "crate::severity::read")]
    #[schemars(with = "SeverityValue")]
    pub severity: SeverityValue,
    pub patch_candidates: Vec<PatchCandidate>,
    pub unknowns: Vec<String>,
    pub review_status: ReviewStatus,
    pub local_installation_state: LocalInstallationState,
}

/// Separate counts for advisory groups, affected versions, physical copies, and logical routes.
/// `advisory_groups` and `distinct_affected_versions` are `None` (JSON `null`) when coverage
/// is incomplete so unknown counts are never coerced to zero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScanCounts {
    pub advisory_groups: Option<u64>,
    pub distinct_affected_versions: Option<u64>,
    pub physical_occurrences: u64,
    pub logical_routes: u64,
    pub affected_occurrences: u64,
    pub affected_routes: u64,
    pub unknown_routes: u64,
    pub path_count_is_lower_bound: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScanMetadata {
    pub project_key: String,
    pub project_name: String,
    pub scope_description: String,
    pub lockfile_hashes: BTreeMap<String, String>,
    pub parser_version: String,
    pub started_at: String,
    pub ended_at: String,
    pub mode: ScanMode,
    pub is_sample: bool,
    pub canceled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub scan: ScanMetadata,
    pub counts: ScanCounts,
    pub occurrences: Vec<Occurrence>,
    pub edges: Vec<DependencyEdge>,
    pub advisories: Vec<Advisory>,
    pub findings: Vec<Finding>,
}

impl ScanReport {
    pub fn validate_paths(&self) -> Result<(), ProtocolError> {
        for occurrence in &self.occurrences {
            if let Some(obs) = &occurrence.observation {
                obs.source_location.validate()?;
            }
        }
        for edge in &self.edges {
            edge.source_location.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExceptionDecisionEntry {
    pub decided_at: String,
    pub status: ReviewStatus,
    pub actor: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExceptionRecord {
    pub id: String,
    pub project_key: String,
    pub ecosystem: String,
    pub canonical_package: String,
    pub advisory_id: String,
    pub scope: String,
    pub rationale: String,
    pub owner: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    pub history: Vec<ExceptionDecisionEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonOutcome {
    Remaining,
    ResolvedInLockfile,
    Unverified,
    Introduced,
    Withdrawn,
    ScopeChanged,
    NoApplicableFindings,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonChangeCause {
    NewlyInstalled,
    NewlyDisclosed,
    MovedPackage,
    RemovedWorkspace,
    LockfileUpdated,
    SourceOutage,
    ScopeChanged,
    AdvisoryWithdrawn,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonGroup {
    pub ecosystem: String,
    pub canonical_package: String,
    pub advisory_id: String,
    pub aliases: Vec<String>,
    pub outcome: ComparisonOutcome,
    pub baseline_affected_routes: Vec<String>,
    pub target_affected_routes: Vec<String>,
    pub resolved_routes: Vec<String>,
    pub introduced_routes: Vec<String>,
    pub target_unknown_routes: Vec<String>,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_cause: Option<ComparisonChangeCause>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub baseline_paths: Vec<DependencyPath>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub target_paths: Vec<DependencyPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonReport {
    pub baseline_scan_id: String,
    pub target_scan_id: String,
    pub baseline_label: String,
    pub target_label: String,
    pub equivalent_scope: bool,
    pub source_revisions: BTreeMap<String, String>,
    pub overall_outcome: ComparisonOutcome,
    pub groups: Vec<ComparisonGroup>,
    pub source_changes: Vec<String>,
    pub local_drift_notes: Vec<String>,
}
