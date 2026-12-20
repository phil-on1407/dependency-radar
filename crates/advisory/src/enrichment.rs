use std::collections::BTreeMap;
use std::io::Read;

use flate2::read::GzDecoder;
use philon_radar_core::{EdgeKind, Finding, SeverityValue};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const DEFAULT_MAX_FEED_BYTES: usize = 32 * 1024 * 1024;
pub const EPSS_PREDICTION_WINDOW: &str = "30-day exploitation probability forecast";

#[derive(Debug, Error)]
pub enum EnrichmentError {
    #[error("Feed exceeded size limit ({limit} bytes).")]
    FeedTooLarge { limit: usize },
    #[error("Malformed enrichment feed: {0}")]
    Malformed(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum EnrichmentState<T> {
    Present { value: T },
    AbsentInDatedCatalog { catalog_date: String },
    Stale { catalog_date: String, value: Option<T> },
    NotApplicableNoCve,
    Unavailable { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KevEntry {
    pub cve_id: String,
    pub date_added: Option<String>,
    pub due_date: Option<String>,
    pub known_ransomware: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KevCatalog {
    pub catalog_version: String,
    pub date_released: String,
    pub is_stale: bool,
    pub entries: BTreeMap<String, KevEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawKevEntry {
    #[serde(rename = "cveID")]
    cve_id: String,
    #[serde(default)]
    date_added: Option<String>,
    #[serde(default)]
    due_date: Option<String>,
    #[serde(default)]
    known_ransomware_campaign_use: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawKevCatalog {
    #[serde(default)]
    catalog_version: Option<String>,
    date_released: String,
    vulnerabilities: Vec<RawKevEntry>,
}

pub fn parse_kev_json(bytes: &[u8], max_bytes: usize, is_stale: bool) -> Result<KevCatalog, EnrichmentError> {
    if bytes.len() > max_bytes {
        return Err(EnrichmentError::FeedTooLarge { limit: max_bytes });
    }
    let raw: RawKevCatalog =
        serde_json::from_slice(bytes).map_err(|e| EnrichmentError::Malformed(e.to_string()))?;
    let mut entries = BTreeMap::new();
    for v in raw.vulnerabilities {
        let key = v.cve_id.trim().to_ascii_uppercase();
        if !key.is_empty() {
            entries.insert(
                key.clone(),
                KevEntry {
                    cve_id: key,
                    date_added: v.date_added,
                    due_date: v.due_date,
                    known_ransomware: v.known_ransomware_campaign_use,
                },
            );
        }
    }
    Ok(KevCatalog {
        catalog_version: raw.catalog_version.unwrap_or_else(|| "unknown".to_string()),
        date_released: raw.date_released,
        is_stale,
        entries,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpssEntry {
    pub cve_id: String,
    /// Probability in 0.0..=1.0 (legitimate 0.0 is preserved distinctly from unavailable).
    pub probability: f64,
    /// Percentile in 0.0..=1.0 (kept separate from probability).
    pub percentile: f64,
    pub score_date: String,
    pub prediction_window: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EpssCatalog {
    pub score_date: String,
    pub is_stale: bool,
    pub entries: BTreeMap<String, EpssEntry>,
}

#[derive(Debug, Deserialize)]
struct RawFirstEpssItem {
    cve: String,
    epss: String,
    percentile: String,
    date: String,
}

#[derive(Debug, Deserialize)]
struct RawFirstEpssResponse {
    data: Vec<RawFirstEpssItem>,
}

pub fn parse_epss_json(bytes: &[u8], max_bytes: usize, is_stale: bool) -> Result<EpssCatalog, EnrichmentError> {
    if bytes.len() > max_bytes {
        return Err(EnrichmentError::FeedTooLarge { limit: max_bytes });
    }
    let raw: RawFirstEpssResponse =
        serde_json::from_slice(bytes).map_err(|e| EnrichmentError::Malformed(e.to_string()))?;
    let mut entries = BTreeMap::new();
    let mut score_date = "unknown".to_string();
    for item in raw.data {
        let probability: f64 = item
            .epss
            .trim()
            .parse()
            .map_err(|_| EnrichmentError::Malformed("invalid_epss_probability".to_string()))?;
        let percentile: f64 = item
            .percentile
            .trim()
            .parse()
            .map_err(|_| EnrichmentError::Malformed("invalid_epss_percentile".to_string()))?;
        if !(0.0..=1.0).contains(&probability) || !(0.0..=1.0).contains(&percentile) {
            return Err(EnrichmentError::Malformed("epss_score_out_of_range".to_string()));
        }
        score_date = item.date.clone();
        let key = item.cve.trim().to_ascii_uppercase();
        entries.insert(
            key.clone(),
            EpssEntry {
                cve_id: key,
                probability,
                percentile,
                score_date: item.date,
                prediction_window: EPSS_PREDICTION_WINDOW.to_string(),
            },
        );
    }
    Ok(EpssCatalog {
        score_date,
        is_stale,
        entries,
    })
}

pub fn parse_epss_csv(raw_csv: &str, is_stale: bool) -> Result<EpssCatalog, EnrichmentError> {
    let mut score_date = "unknown".to_string();
    let mut entries = BTreeMap::new();
    let mut saw_header = false;

    for line in raw_csv.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#') {
            if let Some(pos) = trimmed.find("score_date:") {
                let field = trimmed[pos + "score_date:".len()..].trim();
                score_date = field.split(['T', ' ', ',']).next().unwrap_or_default().to_string();
            }
            continue;
        }
        if !saw_header && trimmed.to_ascii_lowercase().starts_with("cve,epss,percentile") {
            saw_header = true;
            continue;
        }
        let cols: Vec<&str> = trimmed.split(',').collect();
        if cols.len() < 3 {
            return Err(EnrichmentError::Malformed("invalid_epss_csv_row".to_string()));
        }
        let cve = cols[0].trim().to_ascii_uppercase();
        let probability: f64 = cols[1]
            .trim()
            .parse()
            .map_err(|_| EnrichmentError::Malformed("invalid_epss_csv_probability".to_string()))?;
        let percentile: f64 = cols[2]
            .trim()
            .parse()
            .map_err(|_| EnrichmentError::Malformed("invalid_epss_csv_percentile".to_string()))?;
        if !(0.0..=1.0).contains(&probability) || !(0.0..=1.0).contains(&percentile) {
            return Err(EnrichmentError::Malformed("epss_csv_score_out_of_range".to_string()));
        }
        entries.insert(
            cve.clone(),
            EpssEntry {
                cve_id: cve,
                probability,
                percentile,
                score_date: score_date.clone(),
                prediction_window: EPSS_PREDICTION_WINDOW.to_string(),
            },
        );
    }

    Ok(EpssCatalog {
        score_date,
        is_stale,
        entries,
    })
}

/// Decompresses a gzipped EPSS CSV with a strict decompressed byte ceiling.
pub fn parse_epss_csv_gz(
    compressed: &[u8],
    max_decompressed_bytes: usize,
    is_stale: bool,
) -> Result<EpssCatalog, EnrichmentError> {
    let decoder = GzDecoder::new(compressed);
    let mut text = String::new();
    decoder
        .take((max_decompressed_bytes + 1) as u64)
        .read_to_string(&mut text)
        .map_err(|e| EnrichmentError::Malformed(format!("gzip_decode_failed:{e}")))?;
    if text.len() > max_decompressed_bytes {
        return Err(EnrichmentError::FeedTooLarge {
            limit: max_decompressed_bytes,
        });
    }
    parse_epss_csv(&text, is_stale)
}

#[derive(Debug, Default)]
pub struct EnrichmentIndex {
    pub kev: Option<KevCatalog>,
    pub kev_unavailable_reason: Option<String>,
    pub epss: Option<EpssCatalog>,
    pub epss_unavailable_reason: Option<String>,
}

fn cve_ids_for_finding(finding: &Finding) -> Vec<String> {
    let mut cves = Vec::new();
    if finding.advisory_id.to_ascii_uppercase().starts_with("CVE-") {
        cves.push(finding.advisory_id.to_ascii_uppercase());
    }
    for alias in &finding.aliases {
        let upper = alias.to_ascii_uppercase();
        if upper.starts_with("CVE-") && !cves.contains(&upper) {
            cves.push(upper);
        }
    }
    cves
}

#[derive(Debug, Clone)]
pub struct RankedFinding<'a> {
    pub finding: &'a Finding,
    pub kev: EnrichmentState<KevEntry>,
    pub epss: EnrichmentState<EpssEntry>,
    pub has_runtime_path: bool,
    pub ranking_explanation: String,
}

/// Deterministically sorts findings by known exploitation (KEV), runtime exposure path,
/// upstream severity score, available EPSS probability, and stable advisory ID tie-breaker.
/// Missing enrichment NEVER erases an OSV hit or becomes a zero score.
pub fn rank_findings<'a>(
    findings: &'a [Finding],
    index: &EnrichmentIndex,
) -> Vec<RankedFinding<'a>> {
    let mut ranked: Vec<RankedFinding<'a>> = findings
        .iter()
        .map(|finding| {
            let cves = cve_ids_for_finding(finding);
            let kev = if cves.is_empty() {
                EnrichmentState::NotApplicableNoCve
            } else if let Some(catalog) = &index.kev {
                let hit = cves.iter().find_map(|c| catalog.entries.get(c).cloned());
                if catalog.is_stale {
                    EnrichmentState::Stale {
                        catalog_date: catalog.date_released.clone(),
                        value: hit,
                    }
                } else if let Some(val) = hit {
                    EnrichmentState::Present { value: val }
                } else {
                    EnrichmentState::AbsentInDatedCatalog {
                        catalog_date: catalog.date_released.clone(),
                    }
                }
            } else {
                EnrichmentState::Unavailable {
                    reason: index
                        .kev_unavailable_reason
                        .clone()
                        .unwrap_or_else(|| "KEV catalog not loaded.".to_string()),
                }
            };

            let epss = if cves.is_empty() {
                EnrichmentState::NotApplicableNoCve
            } else if let Some(catalog) = &index.epss {
                // Pick the highest legitimate EPSS entry among matching CVE aliases.
                let hit = cves
                    .iter()
                    .filter_map(|c| catalog.entries.get(c))
                    .max_by(|a, b| a.probability.total_cmp(&b.probability))
                    .cloned();
                if catalog.is_stale {
                    EnrichmentState::Stale {
                        catalog_date: catalog.score_date.clone(),
                        value: hit,
                    }
                } else if let Some(val) = hit {
                    EnrichmentState::Present { value: val }
                } else {
                    EnrichmentState::AbsentInDatedCatalog {
                        catalog_date: catalog.score_date.clone(),
                    }
                }
            } else {
                EnrichmentState::Unavailable {
                    reason: index
                        .epss_unavailable_reason
                        .clone()
                        .unwrap_or_else(|| "EPSS scores not loaded.".to_string()),
                }
            };

            let has_runtime_path = finding
                .affected_paths
                .iter()
                .any(|p| p.effective_scope == EdgeKind::Runtime);

            let mut parts = Vec::new();
            match &kev {
                EnrichmentState::Present { value } => {
                    parts.push(format!("Listed in CISA KEV ({})", value.cve_id));
                }
                EnrichmentState::Stale { value: Some(v), catalog_date } => {
                    parts.push(format!("In stale KEV catalog {catalog_date} ({})", v.cve_id));
                }
                EnrichmentState::AbsentInDatedCatalog { catalog_date } => {
                    parts.push(format!("Not in KEV catalog dated {catalog_date}"));
                }
                EnrichmentState::NotApplicableNoCve => parts.push("KEV n/a (no CVE alias)".to_string()),
                EnrichmentState::Unavailable { .. } => parts.push("KEV unavailable".to_string()),
                EnrichmentState::Stale { value: None, catalog_date } => {
                    parts.push(format!("KEV stale ({catalog_date})"));
                }
            }
            parts.push(if has_runtime_path {
                "runtime path".to_string()
            } else {
                "dev/non-runtime path".to_string()
            });
            match &epss {
                EnrichmentState::Present { value } => {
                    parts.push(format!(
                        "EPSS {:.4} (p{:.1}) as of {}",
                        value.probability,
                        value.percentile * 100.0,
                        value.score_date
                    ));
                }
                EnrichmentState::NotApplicableNoCve => parts.push("EPSS n/a (no CVE)".to_string()),
                EnrichmentState::Unavailable { .. } => parts.push("EPSS unavailable".to_string()),
                EnrichmentState::AbsentInDatedCatalog { catalog_date } => {
                    parts.push(format!("EPSS absent in {catalog_date}"));
                }
                EnrichmentState::Stale { catalog_date, .. } => {
                    parts.push(format!("EPSS stale ({catalog_date})"));
                }
            }

            RankedFinding {
                finding,
                kev,
                epss,
                has_runtime_path,
                ranking_explanation: parts.join(" · "),
            }
        })
        .collect();

    ranked.sort_by(|a, b| {
        let kev_rank = |k: &EnrichmentState<KevEntry>| match k {
            EnrichmentState::Present { .. } => 0u8,
            EnrichmentState::Stale { value: Some(_), .. } => 1,
            _ => 2,
        };
        let sev_score = |f: &Finding| match &f.severity {
            SeverityValue::Known { score: Some(s), .. } => *s,
            _ => -1.0,
        };
        let epss_score = |e: &EnrichmentState<EpssEntry>| match e {
            EnrichmentState::Present { value } => value.probability,
            EnrichmentState::Stale { value: Some(v), .. } => v.probability,
            _ => -1.0,
        };

        kev_rank(&a.kev)
            .cmp(&kev_rank(&b.kev))
            .then_with(|| b.has_runtime_path.cmp(&a.has_runtime_path))
            .then_with(|| sev_score(b.finding).total_cmp(&sev_score(a.finding)))
            .then_with(|| epss_score(&b.epss).total_cmp(&epss_score(&a.epss)))
            .then_with(|| a.finding.advisory_id.cmp(&b.finding.advisory_id))
    });

    ranked
}
