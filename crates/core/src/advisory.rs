use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::{Advisory, SourceStatus};

/// Deduplication key for advisory lookups: approved ecosystem, canonical public name, exact version.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LookupKey {
    pub ecosystem: String,
    pub canonical_name: String,
    pub exact_version: String,
}

impl LookupKey {
    pub fn new(
        ecosystem: impl Into<String>,
        canonical_name: impl Into<String>,
        exact_version: impl Into<String>,
    ) -> Self {
        Self {
            ecosystem: ecosystem.into(),
            canonical_name: canonical_name.into(),
            exact_version: exact_version.into(),
        }
    }

    pub fn formatted(&self) -> String {
        format!(
            "{}/{}@{}",
            self.ecosystem, self.canonical_name, self.exact_version
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LookupResult {
    Ok { advisory_ids: Vec<String> },
    Partial { advisory_ids: Vec<String>, reason: String, retryable: bool },
    Failed { reason: String, retryable: bool },
    OutOfScope { reason: String },
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LookupError {
    #[error("Advisory '{id}' not found in source")]
    NotFound { id: String },
    #[error("Fixture transport cannot be used in scan mode '{mode:?}'")]
    FixtureDisallowed { mode: crate::model::ScanMode },
    #[error("Lookup transport failure: {0}")]
    Transport(String),
}

/// Injectable interface for advisory lookup sources (fixture transport, offline index, or live OSV).
pub trait AdvisoryLookup {
    fn source_status(&self) -> SourceStatus;
    fn last_known(&self, _key: &str) -> Option<String> { None }
    fn query_keys(&self, keys: &[LookupKey]) -> BTreeMap<String, LookupResult>;
    fn fetch_advisory(&self, id: &str) -> Result<Advisory, LookupError>;
    fn retry_key(&self, key: &LookupKey) -> LookupResult;
}
