//! One ecosystem per OSV JSON or gzip import. No archive paths are extracted.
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
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};

pub const BUDGET: usize = 128 * 1024 * 1024;
const ECOSYSTEMS: &[&str] = &[
    "npm",
    "PyPI",
    "crates.io",
    "Packagist",
    "Go",
    "Maven",
    "NuGet",
    "Pub",
    "RubyGems",
];
const GENERATIONS_PER_ECOSYSTEM: usize = 3;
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
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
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
    #[serde(default)]
    pub active: bool,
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
        || !ECOSYSTEMS.contains(&f.ecosystem.as_str())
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
            active: false,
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
    pub fn open_read_only(path: impl AsRef<Path>) -> Result<Self> {
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| "Select an existing, readable offline OSV index.")?;
        db.execute_batch("PRAGMA trusted_schema=OFF;").map_err(db_error)?;
        Ok(Self(db))
    }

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
        // Protect the latest import of each ecosystem before retaining older copies.
        let rows = generations(&tx, now)?;
        let mut available = budget.min(BUDGET);
        for (_, feed) in rows.iter().filter(|(_, f)| f.active) {
            available = available
                .checked_sub(feed.bytes)
                .ok_or("Active feeds exceed the local index budget.")?;
        }
        let mut retained = BTreeMap::new();
        for (seq, feed) in rows.iter().filter(|(_, f)| !f.active) {
            let count = retained.entry(&feed.ecosystem).or_insert(0);
            if *count < GENERATIONS_PER_ECOSYSTEM - 1 && feed.bytes <= available {
                available -= feed.bytes;
                *count += 1;
            } else {
                tx.execute("DELETE FROM generations WHERE seq = ?1", [seq])
                    .map_err(db_error)?;
            }
        }
        let ok: String = tx
            .query_row("PRAGMA quick_check", [], |row| row.get(0))
            .map_err(db_error)?;
        if ok != "ok" || cancel.is_canceled() {
            return Err("Index promotion canceled or failed integrity check.".into());
        }
        tx.commit().map_err(db_error)?;
        Ok(Preview { active: true, ..p })
    }
    pub fn clear(&self) -> Result<()> {
        self.0
            .execute("DELETE FROM generations", [])
            .map_err(db_error)?;
        Ok(())
    }
    pub fn remove_ecosystem(&mut self, ecosystem: &str, digests: &[String], now: i64) -> Result<()> {
        let tx = self.0.transaction().map_err(db_error)?;
        let rows: Vec<_> = generations(&tx, now)?
            .into_iter()
            .filter(|(_, feed)| feed.ecosystem == ecosystem)
            .collect();
        if rows.is_empty() || !rows.iter().map(|(_, feed)| &feed.sha256).eq(digests) {
            return Err("Feeds changed. Open Index history and review the removal again.".into());
        }
        for (seq, _) in rows {
            tx.execute("DELETE FROM generations WHERE seq = ?1", [seq])
                .map_err(db_error)?;
        }
        tx.commit().map_err(db_error)
    }
    pub fn history(&self, now: i64) -> Result<Vec<Preview>> {
        Ok(generations(&self.0, now)?
            .into_iter()
            .map(|(_, feed)| feed)
            .collect())
    }

    pub fn load_for(
        &mut self,
        now: i64,
        keys: &[LookupKey],
        cancel: &CancellationFlag,
    ) -> Result<LocalIndex> {
        let tx = self.0.transaction().map_err(db_error)?;
        let rows = generations(&tx, now)?;
        if rows.is_empty() {
            return Err("Import an offline index first.".into());
        }
        let mut index = LocalIndex::default();
        for key in keys {
            index
                .packages
                .entry((key.ecosystem.clone(), key.canonical_name.clone()))
                .or_default();
            index
                .sources
                .entry(key.ecosystem.clone())
                .or_insert_with(|| SourceStatus {
                    source_id: format!("offline-osv/{}", key.ecosystem),
                    display_name: format!("Offline OSV · {}", key.ecosystem),
                    revision: None,
                    freshness: SourceFreshness::Unavailable,
                    updated_at: None,
                    is_sample: false,
                    note: None,
                });
        }
        for (seq, mut meta) in rows.into_iter().filter(|(_, f)| f.active) {
            if cancel.is_canceled() {
                break;
            }
            let Some(source) = index.sources.get_mut(&meta.ecosystem) else {
                continue;
            };
            let data: Vec<u8> = tx
                .query_row(
                    "SELECT data FROM generations WHERE seq = ?1",
                    [seq],
                    |row| row.get(0),
                )
                .map_err(db_error)?;
            let (p, records) = decode(&data, now)?;
            meta.active = false;
            if p != meta {
                return Err("Index metadata or checksum mismatch.".into());
            }
            source.revision = Some(p.sha256);
            source.updated_at = Some(p.generated);
            source.note = Some(p.license);
            source.freshness = if p.stale {
                SourceFreshness::Stale
            } else {
                SourceFreshness::Fresh
            };
            if p.stale {
                continue;
            }
            for (id, mut r) in records {
                if r.advisory.withdrawn.is_some() {
                    continue;
                }
                let mut relevant = false;
                for a in &r.advisory.affected {
                    if let Some(ids) = index
                        .packages
                        .get_mut(&(a.ecosystem.clone(), a.package_name.clone()))
                    {
                        ids.push(id.clone());
                        relevant = true;
                    }
                }
                if relevant {
                    r.advisory
                        .provenance
                        .source_id
                        .clone_from(&source.source_id);
                    r.advisory.provenance.revision.clone_from(&meta.sha256);
                    // Protocol v1 retrieves details by ID alone. Do not mix two feeds' details.
                    if index.records.insert(id, r).is_some() {
                        return Err("Conflicting advisory ID across offline feeds.".into());
                    }
                }
            }
        }
        Ok(index)
    }
}

fn generations(db: &Connection, now: i64) -> Result<Vec<(i64, Preview)>> {
    // Allow one staged import before pruning history in the write transaction.
    const MAX_ROWS: usize = ECOSYSTEMS.len() * GENERATIONS_PER_ECOSYSTEM + 1;
    let mut stmt = db
        .prepare("SELECT seq, meta, length(data) FROM generations ORDER BY seq DESC LIMIT ?1")
        .map_err(db_error)?;
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    for row in stmt
        .query_map([MAX_ROWS + 1], |row| {
            Ok((
                row.get(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, usize>(2)?,
            ))
        })
        .map_err(db_error)?
    {
        let (seq, raw, bytes) = row.map_err(db_error)?;
        let mut p: Preview = serde_json::from_str(&raw).map_err(|_| "Corrupt index metadata.")?;
        if result.len() >= MAX_ROWS || p.bytes != bytes || bytes > 16 * 1024 * 1024 {
            return Err("Invalid offline index size.".into());
        }
        p.stale = now - date(&p.generated)? > 7 * 86400;
        p.active = seen.insert(p.ecosystem.clone());
        result.push((seq, p));
    }
    Ok(result)
}

#[derive(Default)]
pub struct LocalIndex {
    pub sources: BTreeMap<String, SourceStatus>,
    records: BTreeMap<String, DetailedAdvisoryRecord>,
    packages: BTreeMap<(String, String), Vec<String>>,
}
impl AdvisoryLookup for LocalIndex {
    fn source_status(&self) -> SourceStatus {
        if self.sources.len() == 1 {
            return self.sources.values().next().unwrap().clone();
        }
        SourceStatus {
            source_id: "offline-osv".into(),
            display_name: "Offline OSV".into(),
            revision: None,
            freshness: if !self.sources.is_empty()
                && self
                    .sources
                    .values()
                    .all(|s| s.freshness == SourceFreshness::Fresh)
            {
                SourceFreshness::Fresh
            } else {
                SourceFreshness::Unavailable
            },
            updated_at: None,
            is_sample: false,
            note: None,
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
        match self.sources.get(&k.ecosystem).map(|s| s.freshness) {
            Some(SourceFreshness::Fresh) => {}
            Some(SourceFreshness::Stale) => {
                return failed("Offline index is older than seven days.")
            }
            _ => return failed("Ecosystem absent from the local index."),
        }
        let Some(candidates) = self
            .packages
            .get(&(k.ecosystem.clone(), k.canonical_name.clone()))
        else {
            return failed("Package was not loaded from the offline index.");
        };
        let mut ids = vec![];
        for id in candidates {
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
