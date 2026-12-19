use std::collections::{BTreeMap, BTreeSet};

use philon_radar_core::{validate_advisory_destination, LookupKey, OSV_API_DESTINATION};
use philon_radar_local::CancellationFlag;
use serde::{Deserialize, Serialize};

use crate::transport::{HttpRequest, HttpTransport, TransportError};

pub const DEFAULT_BATCH_SIZE: usize = 100;
pub const DEFAULT_MAX_PAGES_PER_KEY: usize = 20;

#[derive(Debug, Clone, Serialize)]
struct OsvPackageRef<'a> {
    ecosystem: &'a str,
    name: &'a str,
}

#[derive(Debug, Clone, Serialize)]
struct OsvQueryItem<'a> {
    version: &'a str,
    package: OsvPackageRef<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    page_token: Option<&'a str>,
}

#[derive(Debug, Clone, Serialize)]
struct OsvQueryBatchRequest<'a> {
    queries: Vec<OsvQueryItem<'a>>,
}

#[derive(Debug, Clone, Deserialize)]
struct OsvVulnRef {
    id: String,
    #[serde(default)]
    modified: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct OsvBatchResultItem {
    #[serde(default)]
    vulns: Vec<OsvVulnRef>,
    #[serde(default)]
    next_page_token: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct OsvQueryBatchResponse {
    results: Vec<OsvBatchResultItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchHit {
    pub id: String,
    pub modified: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchKeyStatus {
    Complete { hits: Vec<BatchHit> },
    /// Partial pagination or later-page failure: keeps page 1+ hits while blocking a clean result!
    Incomplete {
        partial_hits: Vec<BatchHit>,
        reason: String,
        retryable: bool,
        retry_after_secs: Option<u64>,
    },
    Canceled {
        partial_hits: Vec<BatchHit>,
    },
}

#[derive(Debug, Clone)]
pub struct BatchLookupReport {
    /// Results keyed by formatted deduplicated tuple (`ecosystem/name@version`).
    pub by_key: BTreeMap<String, BatchKeyStatus>,
    /// Fan-out mapping from original caller input indices to deduplicated formatted keys.
    pub input_to_key: Vec<String>,
    pub requests_sent: usize,
    pub canceled: bool,
    pub complete: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct OsvBatchConfig {
    pub max_batch_size: usize,
    pub max_pages_per_key: usize,
}

impl Default for OsvBatchConfig {
    fn default() -> Self {
        Self {
            max_batch_size: DEFAULT_BATCH_SIZE,
            max_pages_per_key: DEFAULT_MAX_PAGES_PER_KEY,
        }
    }
}

pub struct OsvBatchClient<'a> {
    endpoint: String,
    transport: &'a dyn HttpTransport,
    config: OsvBatchConfig,
}

impl<'a> OsvBatchClient<'a> {
    pub fn new(
        base_url: &str,
        transport: &'a dyn HttpTransport,
        config: OsvBatchConfig,
    ) -> Result<Self, String> {
        let valid = validate_advisory_destination(base_url).map_err(|e| e.to_string())?;
        Ok(Self {
            endpoint: format!("{valid}/v1/querybatch"),
            transport,
            config,
        })
    }

    pub fn osv_default(transport: &'a dyn HttpTransport) -> Self {
        Self {
            endpoint: format!("{OSV_API_DESTINATION}/v1/querybatch"),
            transport,
            config: OsvBatchConfig::default(),
        }
    }

    /// Deduplicates exact keys, sends bounded querybatch requests, follows each key's
    /// `next_page_token` strictly without cross-assignment, and preserves partial hits on failure/cancel.
    pub fn query_batch(
        &self,
        keys: &[LookupKey],
        cancel: &CancellationFlag,
    ) -> BatchLookupReport {
        // Deduplicate while preserving deterministic fan-out mapping to original inputs.
        let mut unique_keys: Vec<LookupKey> = Vec::new();
        let mut seen_idx: BTreeMap<String, usize> = BTreeMap::new();
        let mut input_to_key: Vec<String> = Vec::with_capacity(keys.len());

        for key in keys {
            let formatted = key.formatted();
            input_to_key.push(formatted.clone());
            if !seen_idx.contains_key(&formatted) {
                seen_idx.insert(formatted, unique_keys.len());
                unique_keys.push(key.clone());
            }
        }

        let mut hits_by_key: BTreeMap<String, Vec<BatchHit>> = BTreeMap::new();
        let mut seen_hit_ids: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut seen_tokens: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut pages_fetched: BTreeMap<String, usize> = BTreeMap::new();
        let mut by_key: BTreeMap<String, BatchKeyStatus> = BTreeMap::new();

        // Pending queue holds `(LookupKey, Option<page_token>)`.
        let mut pending: Vec<(LookupKey, Option<String>)> =
            unique_keys.into_iter().map(|k| (k, None)).collect();
        let mut requests_sent = 0usize;
        let mut canceled = false;
        let chunk_size = self.config.max_batch_size.max(1);

        while !pending.is_empty() {
            if cancel.is_canceled() {
                canceled = true;
                for (k, _) in pending.drain(..) {
                    let f = k.formatted();
                    let partial = hits_by_key.remove(&f).unwrap_or_default();
                    by_key.insert(f, BatchKeyStatus::Canceled { partial_hits: partial });
                }
                break;
            }

            let take = pending.len().min(chunk_size);
            let batch: Vec<(LookupKey, Option<String>)> = pending.drain(..take).collect();
            let req_body = OsvQueryBatchRequest {
                queries: batch
                    .iter()
                    .map(|(k, tok)| OsvQueryItem {
                        version: &k.exact_version,
                        package: OsvPackageRef {
                            ecosystem: &k.ecosystem,
                            name: &k.canonical_name,
                        },
                        page_token: tok.as_deref(),
                    })
                    .collect(),
            };

            let Ok(encoded) = serde_json::to_string(&req_body) else {
                for (k, _) in batch {
                    let f = k.formatted();
                    let partial = hits_by_key.remove(&f).unwrap_or_default();
                    by_key.insert(
                        f,
                        BatchKeyStatus::Incomplete {
                            partial_hits: partial,
                            reason: "request_serialization_error".to_string(),
                            retryable: false,
                            retry_after_secs: None,
                        },
                    );
                }
                continue;
            };

            requests_sent += 1;
            let resp = match self
                .transport
                .send(&HttpRequest::post_json(&self.endpoint, encoded))
            {
                Ok(r) => r,
                Err(err) => {
                    let (reason, retryable) = match err {
                        TransportError::Timeout => ("timeout".to_string(), true),
                        TransportError::RedirectBlocked => ("redirect_blocked".to_string(), false),
                        TransportError::ResponseTooLarge { .. } => {
                            ("response_too_large".to_string(), false)
                        }
                        TransportError::Network(code) => (format!("network_error:{code}"), true),
                    };
                    for (k, _) in batch {
                        let f = k.formatted();
                        let partial = hits_by_key.remove(&f).unwrap_or_default();
                        by_key.insert(
                            f,
                            BatchKeyStatus::Incomplete {
                                partial_hits: partial,
                                reason: reason.clone(),
                                retryable,
                                retry_after_secs: None,
                            },
                        );
                    }
                    continue;
                }
            };

            if resp.status == 429 || resp.status >= 500 {
                let reason = if resp.status == 429 {
                    "rate_limited".to_string()
                } else {
                    format!("upstream_http_{}", resp.status)
                };
                for (k, _) in batch {
                    let f = k.formatted();
                    let partial = hits_by_key.remove(&f).unwrap_or_default();
                    by_key.insert(
                        f,
                        BatchKeyStatus::Incomplete {
                            partial_hits: partial,
                            reason: reason.clone(),
                            retryable: true,
                            retry_after_secs: resp.retry_after_secs,
                        },
                    );
                }
                continue;
            }

            if !(200..300).contains(&resp.status) {
                for (k, _) in batch {
                    let f = k.formatted();
                    let partial = hits_by_key.remove(&f).unwrap_or_default();
                    by_key.insert(
                        f,
                        BatchKeyStatus::Incomplete {
                            partial_hits: partial,
                            reason: format!("validation_http_{}", resp.status),
                            retryable: false,
                            retry_after_secs: None,
                        },
                    );
                }
                continue;
            }

            let parsed: OsvQueryBatchResponse = match serde_json::from_slice(&resp.body) {
                Ok(p) => p,
                Err(_) => {
                    for (k, _) in batch {
                        let f = k.formatted();
                        let partial = hits_by_key.remove(&f).unwrap_or_default();
                        by_key.insert(
                            f,
                            BatchKeyStatus::Incomplete {
                                partial_hits: partial,
                                reason: "invalid_json_response".to_string(),
                                retryable: false,
                                retry_after_secs: None,
                            },
                        );
                    }
                    continue;
                }
            };

            // Strictly verify response length matches query length (never shift indices!).
            if parsed.results.len() != batch.len() {
                let expected_len = batch.len();
                let received_len = parsed.results.len();
                for (k, _) in batch {
                    let f = k.formatted();
                    let partial = hits_by_key.remove(&f).unwrap_or_default();
                    by_key.insert(
                        f,
                        BatchKeyStatus::Incomplete {
                            partial_hits: partial,
                            reason: format!(
                                "batch_length_mismatch: expected {expected_len}, received {received_len}"
                            ),
                            retryable: true,
                            retry_after_secs: None,
                        },
                    );
                }
                continue;
            }

            let mut next_page_pending = Vec::new();
            for ((key, _sent_tok), item) in batch.into_iter().zip(parsed.results.into_iter()) {
                let f = key.formatted();
                let hit_vec = hits_by_key.entry(f.clone()).or_default();
                let id_set = seen_hit_ids.entry(f.clone()).or_default();
                for vuln in item.vulns {
                    if id_set.insert(vuln.id.clone()) {
                        hit_vec.push(BatchHit {
                            id: vuln.id,
                            modified: vuln.modified,
                        });
                    }
                }
                let fetched = pages_fetched.entry(f.clone()).or_insert(0);
                *fetched += 1;

                match item.next_page_token.filter(|t| !t.trim().is_empty()) {
                    Some(token) => {
                        let tok_set = seen_tokens.entry(f.clone()).or_default();
                        if !tok_set.insert(token.clone()) {
                            let partial = hits_by_key.remove(&f).unwrap_or_default();
                            by_key.insert(
                                f,
                                BatchKeyStatus::Incomplete {
                                    partial_hits: partial,
                                    reason: "repeated_page_token".to_string(),
                                    retryable: false,
                                    retry_after_secs: None,
                                },
                            );
                        } else if *fetched >= self.config.max_pages_per_key {
                            let partial = hits_by_key.remove(&f).unwrap_or_default();
                            by_key.insert(
                                f,
                                BatchKeyStatus::Incomplete {
                                    partial_hits: partial,
                                    reason: "max_pages_exceeded".to_string(),
                                    retryable: false,
                                    retry_after_secs: None,
                                },
                            );
                        } else {
                            next_page_pending.push((key, Some(token)));
                        }
                    }
                    None => {
                        let hits = hits_by_key.remove(&f).unwrap_or_default();
                        by_key.insert(f, BatchKeyStatus::Complete { hits });
                    }
                }
            }

            pending.extend(next_page_pending);
        }

        let complete = !canceled
            && by_key
                .values()
                .all(|s| matches!(s, BatchKeyStatus::Complete { .. }));

        BatchLookupReport {
            by_key,
            input_to_key,
            requests_sent,
            canceled,
            complete,
        }
    }
}
