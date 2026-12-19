//! Single-ecosystem OSV JSON or one gzip stream. No archive paths are extracted.
use crate::{
    parse_osv_vuln_json, validate_advisory_id, DetailFetchOutcome, DetailedAdvisoryRecord,
};
use chrono::DateTime;
use philon_radar_core::{
    Advisory, AdvisoryLookup, LookupError, LookupKey, LookupResult, SourceFreshness, SourceStatus,
};
use philon_radar_local::CancellationFlag;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Read, path::Path};

pub const BUDGET: usize = 128 * 1024 * 1024;
type Result<T> = std::result::Result<T, String>;
#[derive(Deserialize)]
struct Feed {
    source: String,
    ecosystem: String,
    license: String,
    generated: String,
    complete: bool,
    records: Vec<serde_json::Value>,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub source: String,
    pub ecosystem: String,
    pub license: String,
    pub generated: String,
    pub records: usize,
    pub bytes: usize,
    pub expanded: usize,
    pub budget: usize,
    pub sha256: String,
    pub stale: bool,
}

pub fn bytes(path: &Path) -> Result<Vec<u8>> {
    if !matches!(
        path.extension().and_then(|s| s.to_str()),
        Some("json" | "gz")
    ) || !path.is_file()
    {
        return Err("Choose a local OSV JSON or gzip file.".into());
    }
    let mut b = vec![];
    std::fs::File::open(path)
        .map_err(|_| "Cannot open feed.")?
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut b)
        .map_err(|_| "Cannot read feed.")?;
    Ok(b)
}
fn date(s: &str) -> Result<i64> {
    DateTime::parse_from_rfc3339(s)
        .map(|t| t.timestamp())
        .map_err(|_| "Invalid OSV date.".into())
}
fn decode(data: &[u8], now: i64) -> Result<(Preview, BTreeMap<String, DetailedAdvisoryRecord>)> {
    if data.len() > 16 * 1024 * 1024 {
        return Err("Compressed file exceeds 16 MiB.".into());
    }
    let mut expanded = vec![];
    if data.starts_with(&[31, 139]) {
        let mut decoder = flate2::bufread::GzDecoder::new(data);
        decoder
            .by_ref()
            .take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut expanded)
            .map_err(|_| "Invalid gzip stream.")?;
        if !decoder.into_inner().is_empty() || expanded.len() > 32 * 1024 * 1024 {
            return Err("Excessive expansion or multiple streams.".into());
        }
    } else {
        expanded.extend_from_slice(data)
    }
    let f: Feed = serde_json::from_slice(&expanded)
        .map_err(|_| "Expected a single ecosystem OSV JSON envelope.")?;
    let ts = date(&f.generated)?;
    if f.source != "OSV"
        || f.license.trim().is_empty()
        || f.license.len() > 256
        || !f.complete
        || f.records.is_empty()
        || f.records.len() > 20000
        || ts > now + 300
        || !matches!(
            f.ecosystem.as_str(),
            "npm"
                | "PyPI"
                | "crates.io"
                | "Packagist"
                | "Go"
                | "Maven"
                | "NuGet"
                | "Pub"
                | "RubyGems"
        )
    {
        return Err("Incomplete, future-dated or unsupported feed.".into());
    }
    let mut records = BTreeMap::new();
    for item in f.records {
        let raw = serde_json::to_vec(&item).map_err(|_| "Invalid entry.")?;
        if raw.len() > 1024 * 1024 {
            return Err("OSV entry exceeds 1 MiB.".into());
        }
        let DetailFetchOutcome::Found(r) = parse_osv_vuln_json(&raw, "") else {
            return Err("Malformed OSV record.".into());
        };
        let a = &r.advisory;
        if validate_advisory_id(&a.id).is_err()
            || date(a.modified.as_deref().unwrap_or(""))? > ts
            || a.withdrawn
                .as_deref()
                .map(date)
                .transpose()?
                .is_some_and(|t| t > ts)
            || a.affected.is_empty()
            || a.affected
                .iter()
                .any(|p| p.ecosystem != f.ecosystem || p.package_name.is_empty())
        {
            return Err("Invalid OSV identity, date or ecosystem.".into());
        }
        if records.insert(a.id.clone(), *r).is_some() {
            return Err("Duplicate OSV record.".into());
        }
    }
    Ok((
        Preview {
            source: f.source,
            ecosystem: f.ecosystem,
            license: f.license,
            generated: f.generated,
            records: records.len(),
            bytes: data.len(),
            expanded: expanded.len(),
            budget: BUDGET,
            sha256: hex::encode(Sha256::digest(data)),
            stale: now - ts > 7 * 86400,
        },
        records,
    ))
}
pub fn preview(data: &[u8], now: i64) -> Result<Preview> {
    decode(data, now).map(|p| p.0)
}
pub struct Index(Connection);
fn db_error(_: rusqlite::Error) -> String {
    "Cannot update the local index. Check free space and file permissions.".into()
}
impl Index {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let db = Connection::open(path).map_err(db_error)?;
        db.execute_batch("PRAGMA trusted_schema=OFF; CREATE TABLE IF NOT EXISTS generations (seq INTEGER PRIMARY KEY, meta TEXT NOT NULL, data BLOB NOT NULL);").map_err(db_error)?;
        Ok(Self(db))
    }
    pub fn import(
        &mut self,
        data: &[u8],
        digest: &str,
        now: i64,
        budget: usize,
        cancel: &CancellationFlag,
    ) -> Result<Preview> {
        let p = preview(data, now)?;
        if p.sha256 != digest || p.expanded.saturating_mul(4) > budget.min(BUDGET) {
            return Err("Feed changed or exceeds disk budget.".into());
        }
        let tx = self.0.transaction().map_err(db_error)?;
        tx.execute(
            "INSERT INTO generations(meta,data) VALUES(?1,?2)",
            params![
                serde_json::to_string(&p).map_err(|_| "Invalid metadata.")?,
                data
            ],
        )
        .map_err(db_error)?;
        tx.execute("DELETE FROM generations WHERE seq NOT IN (SELECT seq FROM generations ORDER BY seq DESC LIMIT 3)",[]).map_err(db_error)?;
        let ok: String = tx
            .query_row("PRAGMA quick_check", [], |row| row.get(0))
            .map_err(db_error)?;
        if ok != "ok" || cancel.is_canceled() {
            return Err("Index promotion canceled or failed integrity check.".into());
        }
        tx.commit().map_err(db_error)?;
        Ok(p)
    }
    pub fn clear(&self) -> Result<()> {
        self.0
            .execute("DELETE FROM generations", [])
            .map_err(db_error)?;
        Ok(())
    }
    pub fn history(&self, now: i64) -> Result<Vec<Preview>> {
        let mut stmt = self
            .0
            .prepare("SELECT meta FROM generations ORDER BY seq DESC LIMIT 3")
            .map_err(db_error)?;
        let mut result = vec![];
        for s in stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(db_error)?
        {
            let mut p: Preview = serde_json::from_str(&s.map_err(db_error)?)
                .map_err(|_| "Corrupt index metadata.")?;
            p.stale = now - date(&p.generated)? > 7 * 86400;
            result.push(p)
        }
        Ok(result)
    }
    pub fn load(&self, now: i64) -> Result<LocalIndex> {
        let data:Vec<u8>=self.0.query_row("SELECT data FROM generations WHERE length(data)<=16777216 ORDER BY seq DESC LIMIT 1",[],|row|row.get(0)).map_err(|_|"Import an offline index first.")?;
        let (p, records) = decode(&data, now)?;
        if self.history(now)?.first().map(|m| &m.sha256) != Some(&p.sha256) {
            return Err("Index checksum mismatch.".into());
        }
        let mut packages: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (id, r) in &records {
            if r.advisory.withdrawn.is_some() {
                continue;
            }
            for a in &r.advisory.affected {
                packages
                    .entry(a.package_name.clone())
                    .or_default()
                    .push(id.clone());
            }
        }
        Ok(LocalIndex {
            p,
            records,
            packages,
        })
    }
}
pub struct LocalIndex {
    p: Preview,
    records: BTreeMap<String, DetailedAdvisoryRecord>,
    packages: BTreeMap<String, Vec<String>>,
}
impl AdvisoryLookup for LocalIndex {
    fn source_status(&self) -> SourceStatus {
        SourceStatus {
            source_id: "offline-osv".into(),
            display_name: format!("Offline OSV · {}", self.p.ecosystem),
            revision: Some(self.p.sha256.clone()),
            freshness: if self.p.stale {
                SourceFreshness::Stale
            } else {
                SourceFreshness::Fresh
            },
            updated_at: Some(self.p.generated.clone()),
            is_sample: false,
            note: Some(self.p.license.clone()),
        }
    }
    fn query_keys(&self, keys: &[LookupKey]) -> BTreeMap<String, LookupResult> {
        keys.iter()
            .map(|k| (k.formatted(), self.retry_key(k)))
            .collect()
    }
    fn retry_key(&self, k: &LookupKey) -> LookupResult {
        let failed = |s: &str| LookupResult::Failed {
            reason: s.into(),
            retryable: false,
        };
        if self.p.stale {
            return failed("Offline index is older than seven days.");
        }
        if k.ecosystem != self.p.ecosystem {
            return failed("Ecosystem absent from the local index.");
        }
        let mut ids = vec![];
        for id in self.packages.get(&k.canonical_name).into_iter().flatten() {
            let r = &self.records[id];
            match crate::ranges::matches_record(
                r,
                &k.ecosystem,
                &k.canonical_name,
                &k.exact_version,
            ) {
                Some(true) => ids.push(id.clone()),
                Some(false) => {}
                None => return failed("Unsupported or incomplete affected range."),
            }
        }
        ids.sort();
        ids.dedup();
        LookupResult::Ok { advisory_ids: ids }
    }
    fn fetch_advisory(&self, id: &str) -> std::result::Result<Advisory, LookupError> {
        self.records
            .get(id)
            .map(|r| r.advisory.clone())
            .ok_or_else(|| LookupError::NotFound { id: id.into() })
    }
}
