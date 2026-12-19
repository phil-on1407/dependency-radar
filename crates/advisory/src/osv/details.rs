use philon_radar_core::{
    validate_advisory_destination, Advisory, AdvisoryAffected, AdvisoryProvenance, AdvisoryRange,
    AdvisoryRangeEvent, AdvisoryReference, SeverityValue, SourceFreshness, OSV_API_DESTINATION,
};
use serde::Deserialize;

use crate::transport::{HttpRequest, HttpTransport};

pub fn validate_advisory_id(id: &str) -> Result<String, String> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err("Advisory ID must be between 1 and 128 characters.".to_string());
    }
    if trimmed.contains("..")
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(format!("Invalid advisory ID '{trimmed}'."));
    }
    Ok(trimmed.to_string())
}

/// Only permits HTTPS reference URLs without embedded credentials.
pub fn validate_reference_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        return None;
    }
    let after_scheme = &trimmed["https://".len()..];
    let authority = after_scheme.split('/').next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    Some(trimmed.to_string())
}

#[derive(Debug, Clone, Deserialize)]
struct RawSeverity {
    #[serde(rename = "type")]
    sev_type: String,
    score: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RawEvent {
    #[serde(default)]
    introduced: Option<String>,
    #[serde(default)]
    fixed: Option<String>,
    #[serde(default)]
    last_affected: Option<String>,
    #[serde(default)]
    limit: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawRange {
    #[serde(rename = "type")]
    range_type: String,
    #[serde(default)]
    events: Vec<RawEvent>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawPkg {
    ecosystem: String,
    name: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RawAffected {
    package: RawPkg,
    #[serde(default)]
    ranges: Vec<RawRange>,
    #[serde(default)]
    versions: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawRef {
    #[serde(rename = "type")]
    ref_type: String,
    url: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RawOsvVuln {
    id: String,
    #[serde(default)]
    modified: Option<String>,
    #[serde(default)]
    withdrawn: Option<String>,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    related: Vec<String>,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    severity: Vec<RawSeverity>,
    #[serde(default)]
    affected: Vec<RawAffected>,
    #[serde(default)]
    references: Vec<RawRef>,
}

#[derive(Debug, Clone)]
pub struct DetailedAdvisoryRecord {
    pub advisory: Advisory,
    pub related_ids: Vec<String>,
    pub explicit_versions: Vec<(String, String, Vec<String>)>,
    pub limits_seen: Vec<(String, String, String)>,
}

#[derive(Debug, Clone)]
pub enum DetailFetchOutcome {
    Found(Box<DetailedAdvisoryRecord>),
    /// Missing or failed detail fetch keeps the batch hit visibly pending instead of dropping it.
    Missing {
        advisory_id: String,
        reason: String,
        retryable: bool,
    },
}

pub struct OsvDetailClient<'a> {
    base_url: String,
    transport: &'a dyn HttpTransport,
}

impl<'a> OsvDetailClient<'a> {
    pub fn new(base_url: &str, transport: &'a dyn HttpTransport) -> Result<Self, String> {
        let valid = validate_advisory_destination(base_url).map_err(|e| e.to_string())?;
        Ok(Self {
            base_url: valid,
            transport,
        })
    }

    pub fn osv_default(transport: &'a dyn HttpTransport) -> Self {
        Self {
            base_url: OSV_API_DESTINATION.to_string(),
            transport,
        }
    }

    pub fn fetch_advisory(&self, id: &str) -> DetailFetchOutcome {
        let safe_id = match validate_advisory_id(id) {
            Ok(v) => v,
            Err(reason) => {
                return DetailFetchOutcome::Missing {
                    advisory_id: id.to_string(),
                    reason,
                    retryable: false,
                };
            }
        };
        let url = format!("{}/v1/vulns/{safe_id}", self.base_url);
        let resp = match self.transport.send(&HttpRequest::get(url)) {
            Ok(r) => r,
            Err(err) => {
                return DetailFetchOutcome::Missing {
                    advisory_id: safe_id,
                    reason: format!("detail_transport_error:{err}"),
                    retryable: true,
                };
            }
        };
        if !(200..300).contains(&resp.status) {
            return DetailFetchOutcome::Missing {
                advisory_id: safe_id,
                reason: format!("detail_http_{}", resp.status),
                retryable: resp.status == 429 || resp.status >= 500,
            };
        }
        parse_osv_vuln_json(&resp.body, &safe_id)
    }
}

pub fn parse_osv_vuln_json(bytes: &[u8], fallback_id: &str) -> DetailFetchOutcome {
    let raw: RawOsvVuln = match serde_json::from_slice(bytes) {
        Ok(r) => r,
        Err(_) => {
            return DetailFetchOutcome::Missing {
                advisory_id: fallback_id.to_string(),
                reason: "invalid_detail_json".to_string(),
                retryable: false,
            };
        }
    };

    let mut explicit_versions = Vec::new();
    let mut limits_seen = Vec::new();
    let mut affected = Vec::new();

    for aff in raw.affected {
        let eco = aff.package.ecosystem;
        let pkg = aff.package.name;
        if !aff.versions.is_empty() {
            explicit_versions.push((eco.clone(), pkg.clone(), aff.versions));
        }
        let mut ranges = Vec::new();
        for r in aff.ranges {
            let mut events = Vec::new();
            for ev in r.events {
                if let Some(lim) = ev.limit {
                    limits_seen.push((eco.clone(), pkg.clone(), lim));
                }
                events.push(AdvisoryRangeEvent {
                    introduced: ev.introduced,
                    fixed: ev.fixed,
                    last_affected: ev.last_affected,
                });
            }
            ranges.push(AdvisoryRange {
                range_type: r.range_type,
                events,
            });
        }
        affected.push(AdvisoryAffected {
            ecosystem: eco,
            package_name: pkg,
            ranges,
        });
    }

    let severities: Vec<SeverityValue> = if raw.severity.is_empty() {
        vec![SeverityValue::Unavailable {
            reason: "Upstream advisory omits severity vector.".to_string(),
        }]
    } else {
        raw.severity
            .into_iter()
            .map(|s| SeverityValue::Known {
                scheme: s.sev_type,
                score: s.score.parse::<f64>().ok(),
                label: Some(s.score),
            })
            .collect()
    };

    // Strip any non-HTTPS or credential-bearing reference URLs.
    let references: Vec<AdvisoryReference> = raw
        .references
        .into_iter()
        .filter_map(|r| {
            validate_reference_url(&r.url).map(|url| AdvisoryReference {
                ref_type: r.ref_type,
                url,
            })
        })
        .collect();

    let revision = raw
        .modified
        .clone()
        .unwrap_or_else(|| "unknown".to_string());

    DetailFetchOutcome::Found(Box::new(DetailedAdvisoryRecord {
        advisory: Advisory {
            id: raw.id,
            source: "osv".to_string(),
            aliases: raw.aliases,
            modified: raw.modified,
            withdrawn: raw.withdrawn,
            summary: raw
                .summary
                .unwrap_or_else(|| "No upstream summary provided.".to_string()),
            affected,
            severities,
            references,
            provenance: AdvisoryProvenance {
                source_id: "osv".to_string(),
                revision,
                is_sample: false,
                freshness: SourceFreshness::Fresh,
            },
        },
        related_ids: raw.related,
        explicit_versions,
        limits_seen,
    }))
}
