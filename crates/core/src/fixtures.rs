use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::advisory::{AdvisoryLookup, LookupError, LookupKey, LookupResult};
use crate::model::{
    Advisory, AdvisoryAffected, AdvisoryProvenance, AdvisoryRange, AdvisoryRangeEvent,
    AdvisoryReference, ScanMode, SeverityValue, SourceFreshness, SourceStatus,
};

pub const FIXTURE_DATE_PLACEHOLDER: &str =
    "2025-08-12T00:00:00Z (synthetic fixture — not live intelligence)";
pub const FIXTURE_SIGNPOST: &str = "SAMPLE · Synthetic offline fixture (not live vulnerability data)";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DemoCaseId {
    A,
    B,
    C,
    D,
}

impl DemoCaseId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
        }
    }

    pub const ALL: [DemoCaseId; 4] = [Self::A, Self::B, Self::C, Self::D];
}

impl FromStr for DemoCaseId {
    type Err = FixtureError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_uppercase().as_str() {
            "A" => Ok(Self::A),
            "B" => Ok(Self::B),
            "C" => Ok(Self::C),
            "D" => Ok(Self::D),
            other => Err(FixtureError::InvalidCaseId(other.to_string())),
        }
    }
}

#[derive(Debug, Error)]
pub enum FixtureError {
    #[error("Invalid demo case '{0}'. Expected one of: A, B, C, D.")]
    InvalidCaseId(String),
    #[error("Fixture data cannot be used in mode '{0:?}'. Fixtures require DemoFixture mode.")]
    FixtureModeRequired(ScanMode),
    #[error("Failed to read fixture file '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("Failed to parse fixture JSON '{path}': {source}")]
    Json {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("Fixture source mode must be 'fixture', found '{0}'.")]
    UnexpectedSourceMode(String),
}

/// Guard ensuring fixture data is only ever constructed inside explicit demo mode.
#[derive(Debug, Clone, Copy)]
pub struct DemoModeToken {
    _private: (),
}

impl DemoModeToken {
    pub fn for_mode(mode: ScanMode) -> Result<Self, FixtureError> {
        reject_fixture_for_mode(mode)?;
        Ok(Self { _private: () })
    }
}

/// Explicitly rejects using sample fixture answers for any non-demo repository scan mode.
pub fn reject_fixture_for_mode(mode: ScanMode) -> Result<(), FixtureError> {
    if mode == ScanMode::DemoFixture {
        Ok(())
    } else {
        Err(FixtureError::FixtureModeRequired(mode))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct FixtureResponseEntry {
    pub status: String,
    #[serde(default)]
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FixtureSourceFile {
    pub mode: String,
    pub revision: String,
    pub scope: Vec<String>,
    pub responses: BTreeMap<String, FixtureResponseEntry>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawOsvEvent {
    #[serde(default)]
    introduced: Option<String>,
    #[serde(default)]
    fixed: Option<String>,
    #[serde(default)]
    last_affected: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawOsvRange {
    #[serde(rename = "type")]
    range_type: String,
    events: Vec<RawOsvEvent>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawOsvPackage {
    ecosystem: String,
    name: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RawOsvAffected {
    package: RawOsvPackage,
    ranges: Vec<RawOsvRange>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawOsvReference {
    #[serde(rename = "type")]
    ref_type: String,
    url: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RawOsvAdvisory {
    id: String,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    modified: Option<String>,
    #[serde(default)]
    withdrawn: Option<String>,
    summary: String,
    affected: Vec<RawOsvAffected>,
    #[serde(default)]
    references: Vec<RawOsvReference>,
}

/// Loaded fixture input for a single deterministic case. Never reads expected.json.
#[derive(Debug, Clone)]
pub struct FixtureCaseData {
    pub case_id: DemoCaseId,
    pub manifest_json: String,
    pub lockfile_json: String,
    pub source: FixtureSourceFile,
    pub advisory: Advisory,
}

pub struct FixtureCaseReader;

impl FixtureCaseReader {
    /// Reads only `{case}/package.json`, `{case}/package-lock.json`, `{case}/source.json`,
    /// and the shared `advisory.json`. Intentionally never touches `expected.json`.
    pub fn load(fixtures_dir: &Path, case_id: DemoCaseId) -> Result<FixtureCaseData, FixtureError> {
        let (manifest_json, lockfile_json, source_raw, advisory_raw) = if fixtures_dir.as_os_str().is_empty() {
            macro_rules! bundled {
                ($case:literal) => {(
                    include_str!(concat!("../../../examples/scan-cases/", $case,"/package.json")).to_string(),
                    include_str!(concat!("../../../examples/scan-cases/", $case,"/package-lock.json")).to_string(),
                    include_str!(concat!("../../../examples/scan-cases/", $case,"/source.json")).to_string(),
                    include_str!("../../../examples/scan-cases/advisory.json").to_string(),
                )}
            }
            match case_id {
                DemoCaseId::A=>bundled!("A"),DemoCaseId::B=>bundled!("B"),
                DemoCaseId::C=>bundled!("C"),DemoCaseId::D=>bundled!("D"),
            }
        }else{
            let case_dir=fixtures_dir.join(case_id.as_str());
            (read_text(&case_dir.join("package.json"))?,read_text(&case_dir.join("package-lock.json"))?,
             read_text(&case_dir.join("source.json"))?,read_text(&fixtures_dir.join("advisory.json"))?)
        };

        let source: FixtureSourceFile =
            serde_json::from_str(&source_raw).map_err(|source| FixtureError::Json {
                path: format!("{}/source.json", case_id.as_str()),
                source,
            })?;
        if source.mode != "fixture" {
            return Err(FixtureError::UnexpectedSourceMode(source.mode));
        }

        let raw_adv: RawOsvAdvisory =
            serde_json::from_str(&advisory_raw).map_err(|source| FixtureError::Json {
                path: "advisory.json".to_string(),
                source,
            })?;

        let advisory = Advisory {
            id: raw_adv.id,
            source: "fixture".to_string(),
            aliases: raw_adv.aliases,
            modified: raw_adv.modified,
            withdrawn: raw_adv.withdrawn,
            summary: raw_adv.summary,
            affected: raw_adv
                .affected
                .into_iter()
                .map(|a| AdvisoryAffected {
                    ecosystem: a.package.ecosystem,
                    package_name: a.package.name,
                    ranges: a
                        .ranges
                        .into_iter()
                        .map(|r| AdvisoryRange {
                            range_type: r.range_type,
                            events: r
                                .events
                                .into_iter()
                                .map(|e| AdvisoryRangeEvent {
                                    introduced: e.introduced,
                                    fixed: e.fixed,
                                    last_affected: e.last_affected,
                                })
                                .collect(),
                        })
                        .collect(),
                })
                .collect(),
            severities: vec![SeverityValue::Unavailable {
                reason: "Synthetic fixture omits upstream CVSS scoring.".to_string(),
            }],
            references: raw_adv
                .references
                .into_iter()
                .map(|r| AdvisoryReference {
                    ref_type: r.ref_type,
                    url: r.url,
                })
                .collect(),
            provenance: AdvisoryProvenance {
                source_id: "fixture-scan-cases".to_string(),
                revision: source.revision.clone(),
                is_sample: true,
                freshness: SourceFreshness::SyntheticFixture,
            },
        };

        Ok(FixtureCaseData {
            case_id,
            manifest_json,
            lockfile_json,
            source,
            advisory,
        })
    }
}

fn read_text(path: &Path) -> Result<String, FixtureError> {
    fs::read_to_string(path).map_err(|source| FixtureError::Io {
        path: path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "fixture-file".to_string()),
        source,
    })
}

/// Deterministic offline lookup transport restricted exclusively to `DemoFixture` mode.
#[derive(Debug, Clone)]
pub struct FixtureTransport {
    case_id: DemoCaseId,
    source: FixtureSourceFile,
    advisories: BTreeMap<String, Advisory>,
}

impl FixtureTransport {
    pub fn new(_token: DemoModeToken, data: &FixtureCaseData) -> Self {
        let mut advisories = BTreeMap::new();
        advisories.insert(data.advisory.id.clone(), data.advisory.clone());
        Self {
            case_id: data.case_id,
            source: data.source.clone(),
            advisories,
        }
    }

    pub fn case_id(&self) -> DemoCaseId {
        self.case_id
    }

    pub fn is_in_scope(&self, key: &LookupKey) -> bool {
        let pkg_scope = format!("{}/{}", key.ecosystem, key.canonical_name);
        self.source.scope.iter().any(|s| s == &pkg_scope)
    }

    fn resolve_single(&self, key: &LookupKey) -> LookupResult {
        if !self.is_in_scope(key) {
            return LookupResult::OutOfScope {
                reason: format!(
                    "Outside synthetic fixture scope ({})",
                    self.source.scope.join(", ")
                ),
            };
        }
        let formatted = key.formatted();
        match self.source.responses.get(&formatted) {
            Some(entry) if entry.status == "ok" => LookupResult::Ok {
                advisory_ids: entry.ids.clone(),
            },
            Some(entry) if entry.status == "timeout" => LookupResult::Failed {
                reason: format!("Fixture lookup timeout for {formatted}"),
                retryable: true,
            },
            Some(entry) => LookupResult::Failed {
                reason: format!("Fixture lookup status '{}' for {formatted}", entry.status),
                retryable: false,
            },
            None => LookupResult::OutOfScope {
                reason: format!("No fixture response recorded for {formatted}"),
            },
        }
    }
}

impl AdvisoryLookup for FixtureTransport {
    fn source_status(&self) -> SourceStatus {
        SourceStatus {
            source_id: "fixture-scan-cases".to_string(),
            display_name: "Synthetic Offline Fixture".to_string(),
            revision: Some(self.source.revision.clone()),
            freshness: SourceFreshness::SyntheticFixture,
            updated_at: Some(FIXTURE_DATE_PLACEHOLDER.to_string()),
            is_sample: true,
            note: Some(FIXTURE_SIGNPOST.to_string()),
        }
    }

    fn query_keys(&self, keys: &[LookupKey]) -> BTreeMap<String, LookupResult> {
        let mut results = BTreeMap::new();
        for key in keys {
            results.insert(key.formatted(), self.resolve_single(key));
        }
        results
    }

    fn fetch_advisory(&self, id: &str) -> Result<Advisory, LookupError> {
        self.advisories
            .get(id)
            .cloned()
            .ok_or_else(|| LookupError::NotFound { id: id.to_string() })
    }

    fn retry_key(&self, key: &LookupKey) -> LookupResult {
        // Retrying in fixture mode deterministically re-evaluates only the requested tuple.
        self.resolve_single(key)
    }
}
