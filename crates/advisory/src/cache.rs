use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use philon_radar_core::{Clock, LookupKey};
use philon_radar_local::CancellationFlag;
use philon_radar_storage::{CachedAdvisoryEntry, Storage};
use serde::{Deserialize, Serialize};

use crate::osv::batch::{BatchHit, BatchKeyStatus, OsvBatchClient};

pub const DEFAULT_CACHE_TTL_SECS: i64 = 24 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshMode {
    UseCache,
    OfflineOnly,
    ForceRefresh,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CachedBatchPayload {
    hits: Vec<BatchHit>,
    parser_version: String,
    source_revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CachedKeyOutcome {
    Fresh {
        hits: Vec<BatchHit>,
        fetched_at: String,
        from_cache: bool,
    },
    /// Historical hits retained without claiming they are current.
    Stale {
        hits: Vec<BatchHit>,
        fetched_at: String,
        reason: String,
    },
    ColdUnavailable {
        reason: String,
    },
    Failed {
        reason: String,
        last_known_hits: Vec<BatchHit>,
        partial_hits: Vec<BatchHit>,
        retryable: bool,
    },
}

pub struct CachePolicy {
    pub source_id: String,
    pub parser_version: String,
    pub source_revision: String,
    pub ttl_secs: i64,
}

impl Default for CachePolicy {
    fn default() -> Self {
        Self {
            source_id: "osv".to_string(),
            parser_version: "npm-v2-v3/0.2.0".to_string(),
            source_revision: "live-1".to_string(),
            ttl_secs: DEFAULT_CACHE_TTL_SECS,
        }
    }
}

fn parse_epoch_secs(iso: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(iso)
        .ok()
        .map(|dt| dt.timestamp())
}

fn format_epoch_rfc3339(epoch_secs: i64) -> String {
    DateTime::<Utc>::from_timestamp(epoch_secs, 0)
        .unwrap_or(DateTime::<Utc>::UNIX_EPOCH)
        .to_rfc3339()
}

/// Evaluates keys against the SQLite advisory cache with an injected clock.
/// Never caches timeouts/errors as misses, never calls `batch_client` in `OfflineOnly` mode,
/// and invalidates cached entries when parser version or source revision changes.
pub fn resolve_with_cache(
    storage: &mut Storage,
    clock: &dyn Clock,
    policy: &CachePolicy,
    refresh_mode: RefreshMode,
    keys: &[LookupKey],
    batch_client: Option<&OsvBatchClient<'_>>,
    cancel: &CancellationFlag,
) -> BTreeMap<String, CachedKeyOutcome> {
    let now_secs = clock.now_epoch_secs();
    let now_iso = format_epoch_rfc3339(now_secs);
    let mut outcomes: BTreeMap<String, CachedKeyOutcome> = BTreeMap::new();
    let mut to_fetch: Vec<LookupKey> = Vec::new();
    let mut stale_by_key: BTreeMap<String, (Vec<BatchHit>, String, String)> = BTreeMap::new();

    for key in keys {
        let formatted = key.formatted();
        let cached = storage
            .get_cached_advisory(&formatted, &policy.source_id)
            .ok()
            .flatten();

        let parsed_cached = cached.and_then(|entry| {
            let payload: CachedBatchPayload = serde_json::from_str(&entry.payload_json).ok()?;
            Some((entry, payload))
        });

        match (refresh_mode, parsed_cached) {
            (RefreshMode::ForceRefresh, Some((entry, payload))) => {
                stale_by_key.insert(
                    formatted,
                    (
                        payload.hits,
                        entry.fetched_at,
                        "manual_refresh_pending".to_string(),
                    ),
                );
                to_fetch.push(key.clone());
            }
            (RefreshMode::ForceRefresh, None) => {
                to_fetch.push(key.clone());
            }
            (RefreshMode::OfflineOnly, Some((entry, payload))) => {
                let age = parse_epoch_secs(&entry.fetched_at)
                    .map(|t| now_secs.saturating_sub(t))
                    .unwrap_or(i64::MAX);
                let version_mismatch = payload.parser_version != policy.parser_version
                    || payload.source_revision != policy.source_revision;
                if !version_mismatch && (0..policy.ttl_secs).contains(&age) {
                    outcomes.insert(
                        formatted,
                        CachedKeyOutcome::Fresh {
                            hits: payload.hits,
                            fetched_at: entry.fetched_at,
                            from_cache: true,
                        },
                    );
                } else {
                    let reason = if version_mismatch {
                        "Parser version or source revision changed (offline stale entry)."
                    } else {
                        "Cached entry expired (offline mode; no outbound refresh performed)."
                    };
                    outcomes.insert(
                        formatted,
                        CachedKeyOutcome::Stale {
                            hits: payload.hits,
                            fetched_at: entry.fetched_at,
                            reason: reason.to_string(),
                        },
                    );
                }
            }
            (RefreshMode::OfflineOnly, None) => {
                outcomes.insert(
                    formatted,
                    CachedKeyOutcome::ColdUnavailable {
                        reason: "Cold offline cache; advisory data has not been checked.".to_string(),
                    },
                );
            }
            (RefreshMode::UseCache, Some((entry, payload))) => {
                let age = parse_epoch_secs(&entry.fetched_at)
                    .map(|t| now_secs.saturating_sub(t))
                    .unwrap_or(i64::MAX);
                let version_mismatch = payload.parser_version != policy.parser_version
                    || payload.source_revision != policy.source_revision;
                if !version_mismatch && (0..policy.ttl_secs).contains(&age) {
                    outcomes.insert(
                        formatted,
                        CachedKeyOutcome::Fresh {
                            hits: payload.hits,
                            fetched_at: entry.fetched_at,
                            from_cache: true,
                        },
                    );
                } else {
                    let reason = if version_mismatch {
                        "Parser version or source revision changed."
                    } else {
                        "Cached entry expired."
                    };
                    stale_by_key.insert(
                        formatted,
                        (payload.hits, entry.fetched_at, reason.to_string()),
                    );
                    to_fetch.push(key.clone());
                }
            }
            (RefreshMode::UseCache, None) => {
                to_fetch.push(key.clone());
            }
        }
    }

    if !to_fetch.is_empty() {
        let Some(client) = batch_client else {
            for key in to_fetch {
                let formatted = key.formatted();
                if let Some((hits, fetched_at, reason)) = stale_by_key.remove(&formatted) {
                    outcomes.insert(
                        formatted,
                        CachedKeyOutcome::Stale {
                            hits,
                            fetched_at,
                            reason: format!("{reason} Advisory transport unavailable."),
                        },
                    );
                } else {
                    outcomes.insert(
                        formatted,
                        CachedKeyOutcome::ColdUnavailable {
                            reason: "Advisory transport unavailable.".to_string(),
                        },
                    );
                }
            }
            return outcomes;
        };

        let batch = client.query_batch(&to_fetch, cancel);
        for key in to_fetch {
            let formatted = key.formatted();
            match batch.by_key.get(&formatted) {
                Some(BatchKeyStatus::Complete { hits }) => {
                    // Cache both positive AND empty complete responses!
                    let payload = CachedBatchPayload {
                        hits: hits.clone(),
                        parser_version: policy.parser_version.clone(),
                        source_revision: policy.source_revision.clone(),
                    };
                    if let Ok(payload_json) = serde_json::to_string(&payload) {
                        let _ = storage.put_cached_advisory(&CachedAdvisoryEntry {
                            cache_key: formatted.clone(),
                            source_id: policy.source_id.clone(),
                            status: "ok".to_string(),
                            payload_json,
                            source_modified: hits.first().and_then(|h| h.modified.clone()),
                            fetched_at: now_iso.clone(),
                        });
                    }
                    outcomes.insert(
                        formatted,
                        CachedKeyOutcome::Fresh {
                            hits: hits.clone(),
                            fetched_at: now_iso.clone(),
                            from_cache: false,
                        },
                    );
                }
                Some(BatchKeyStatus::Incomplete {
                    partial_hits,
                    reason,
                    retryable,
                    ..
                }) => {
                    // NEVER cache failures or timeouts as a miss!
                    let retained = stale_by_key
                        .remove(&formatted)
                        .map(|(h, _, _)| h)
                        .unwrap_or_default();
                    outcomes.insert(
                        formatted,
                        CachedKeyOutcome::Failed {
                            reason: reason.clone(),
                            partial_hits: partial_hits.clone(),
                            last_known_hits: retained,
                            retryable: *retryable,
                        },
                    );
                }
                Some(BatchKeyStatus::Canceled { partial_hits }) => {
                    let retained = stale_by_key
                        .remove(&formatted)
                        .map(|(h, _, _)| h)
                        .unwrap_or_default();
                    outcomes.insert(
                        formatted,
                        CachedKeyOutcome::Failed {
                            reason: "canceled".to_string(),
                            partial_hits: partial_hits.clone(),
                            last_known_hits: retained,
                            retryable: true,
                        },
                    );
                }
                None => {
                    let retained = stale_by_key
                        .remove(&formatted)
                        .map(|(h, _, _)| h)
                        .unwrap_or_default();
                    outcomes.insert(
                        formatted,
                        CachedKeyOutcome::Failed {
                            reason: "missing_batch_result".to_string(),
                            partial_hits: vec![],
                            last_known_hits: retained,
                            retryable: true,
                        },
                    );
                }
            }
        }
    }

    outcomes
}
