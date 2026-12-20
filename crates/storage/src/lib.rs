pub mod migrations;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use chrono::Utc;
use philon_radar_core::{
    redact_audit_note, DecisionAuditEntry, EnvelopeStatus, ProtocolEnvelope, ReviewDecision,
    ReviewDecisionScope, ReviewDecisionStatus, ScanReport,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use migrations::CURRENT_SCHEMA_VERSION;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite storage error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O error initializing storage: {0}")]
    Io(#[from] std::io::Error),
    #[error("Unsupported database schema version {found} (max supported: {supported})")]
    UnsupportedSchemaVersion { found: i64, supported: i64 },
    #[error("Sample/fixture scans must not be stored in real project history.")]
    SampleScanForbidden,
    #[error("Project '{0}' not found in storage.")]
    ProjectNotFound(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredProject {
    pub project_key: String,
    pub display_name: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredScanSummary {
    pub scan_id: String,
    pub project_key: String,
    pub status: String,
    pub mode: String,
    pub complete: bool,
    pub is_latest_good: bool,
    pub started_at: String,
    pub ended_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredConsentPolicy {
    pub project_key: String,
    pub destination: String,
    pub scope_mode: String,
    pub approved_keys: BTreeSet<String>,
    pub updated_at: String,
    pub revoked_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredProjectPreferences {
    pub project_key: String,
    pub scan_mode: String,
    pub filters_json: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedAdvisoryEntry {
    pub cache_key: String,
    pub source_id: String,
    pub status: String,
    pub payload_json: String,
    pub source_modified: Option<String>,
    pub fetched_at: String,
}

pub struct Storage {
    conn: Connection,
}

fn read_snapshot(raw: &str) -> Result<ProtocolEnvelope<ScanReport>,StorageError> {
    let mut scan:ProtocolEnvelope<ScanReport> = serde_json::from_str(raw)?;
    scan.payload.derive_patch_candidates();
    Ok(scan)
}

impl Storage {
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = db_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let mut conn = Connection::open(db_path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if db_path.exists() {
                let _ = fs::set_permissions(db_path, fs::Permissions::from_mode(0o600));
            }
        }
        Self::configure(&mut conn)?;
        migrations::apply_migrations(&mut conn, &Utc::now().to_rfc3339())?;
        Ok(Self { conn })
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        let mut conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(Duration::from_millis(5000))?;
        migrations::apply_migrations(&mut conn, &Utc::now().to_rfc3339())?;
        Ok(Self { conn })
    }

    fn configure(conn: &mut Connection) -> Result<(), StorageError> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.busy_timeout(Duration::from_millis(5000))?;
        Ok(())
    }

    pub fn schema_version(&self) -> Result<i64, StorageError> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?)
    }

    /// Registers or updates a project, storing the host root path separately from portable evidence.
    pub fn upsert_project(
        &mut self,
        project_key: &str,
        display_name: &str,
        local_root_path: &str,
    ) -> Result<(), StorageError> {
        let now = Utc::now().to_rfc3339();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO projects (project_key, display_name, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?3)
             ON CONFLICT(project_key) DO UPDATE SET
               display_name = excluded.display_name,
               updated_at = excluded.updated_at",
            params![project_key, display_name, now],
        )?;
        tx.execute(
            "INSERT INTO local_root_mappings (project_key, local_root_path, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(project_key) DO UPDATE SET
               local_root_path = excluded.local_root_path,
               updated_at = excluded.updated_at",
            params![project_key, local_root_path, now],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn get_local_root(&self, project_key: &str) -> Result<Option<String>, StorageError> {
        Ok(self
            .conn
            .query_row(
                "SELECT local_root_path FROM local_root_mappings WHERE project_key = ?1",
                [project_key],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Updates a project's local root path inside a transaction without touching portable scan history.
    pub fn relocate_project_root(
        &mut self,
        project_key: &str,
        new_local_root_path: &str,
    ) -> Result<bool, StorageError> {
        let now = Utc::now().to_rfc3339();
        let tx = self.conn.transaction()?;
        let exists: i64 = tx.query_row(
            "SELECT COUNT(*) FROM projects WHERE project_key = ?1",
            [project_key],
            |row| row.get(0),
        )?;
        if exists == 0 {
            return Ok(false);
        }
        tx.execute(
            "INSERT INTO local_root_mappings (project_key, local_root_path, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(project_key) DO UPDATE SET
               local_root_path = excluded.local_root_path,
               updated_at = excluded.updated_at",
            params![project_key, new_local_root_path, now],
        )?;
        tx.execute(
            "UPDATE projects SET updated_at = ?2 WHERE project_key = ?1",
            params![project_key, now],
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// Saves per-project scan mode and persisted UI filter state.
    pub fn save_project_preferences(
        &mut self,
        project_key: &str,
        scan_mode: &str,
        filters_json: &str,
    ) -> Result<(), StorageError> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO project_preferences (project_key, scan_mode, filters_json, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(project_key) DO UPDATE SET
               scan_mode = excluded.scan_mode,
               filters_json = excluded.filters_json,
               updated_at = excluded.updated_at",
            params![project_key, scan_mode, filters_json, now],
        )?;
        Ok(())
    }

    pub fn get_project_preferences(
        &self,
        project_key: &str,
    ) -> Result<Option<StoredProjectPreferences>, StorageError> {
        Ok(self
            .conn
            .query_row(
                "SELECT project_key, scan_mode, filters_json, updated_at
                 FROM project_preferences WHERE project_key = ?1",
                [project_key],
                |row| {
                    Ok(StoredProjectPreferences {
                        project_key: row.get(0)?,
                        scan_mode: row.get(1)?,
                        filters_json: row.get(2)?,
                        updated_at: row.get(3)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn list_projects(&self) -> Result<Vec<StoredProject>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT project_key, display_name, created_at, updated_at
             FROM projects ORDER BY updated_at DESC, project_key ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(StoredProject {
                project_key: row.get(0)?,
                display_name: row.get(1)?,
                created_at: row.get(2)?,
                updated_at: row.get(3)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Atomically publishes a scan snapshot inside a transaction.
    /// Rejects sample scans and never lets canceled/failed jobs replace the last valid snapshot.
    pub fn save_scan_snapshot(
        &mut self,
        envelope: &ProtocolEnvelope<ScanReport>,
    ) -> Result<(), StorageError> {
        if envelope.payload.scan.is_sample {
            return Err(StorageError::SampleScanForbidden);
        }
        let project_key = &envelope.payload.scan.project_key;
        let now = Utc::now().to_rfc3339();
        let envelope_json = serde_json::to_string(envelope)?;
        let status_str = serde_json::to_value(envelope.status)?
            .as_str()
            .unwrap_or("unknown")
            .to_string();
        let mode_str = serde_json::to_value(envelope.payload.scan.mode)?
            .as_str()
            .unwrap_or("unknown")
            .to_string();
        let complete_flag: i64 = if envelope.coverage.complete { 1 } else { 0 };
        let promote_good = matches!(
            envelope.status,
            EnvelopeStatus::Completed | EnvelopeStatus::Incomplete
        ) && !envelope.payload.scan.canceled;

        let tx = self.conn.transaction()?;
        if promote_good {
            tx.execute(
                "UPDATE scans SET is_latest_good = 0 WHERE project_key = ?1",
                [project_key],
            )?;
        }
        tx.execute(
            "INSERT INTO scans (
                scan_id, project_key, status, mode, complete, is_latest_good,
                started_at, ended_at, created_at, envelope_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                envelope.scan_id,
                project_key,
                status_str,
                mode_str,
                complete_flag,
                if promote_good { 1 } else { 0 },
                envelope.payload.scan.started_at,
                envelope.payload.scan.ended_at,
                now,
                envelope_json
            ],
        )?;
        for src in &envelope.coverage.sources {
            let freshness = serde_json::to_value(src.freshness)?
                .as_str()
                .unwrap_or("unknown")
                .to_string();
            tx.execute(
                "INSERT INTO source_provenance (scan_id, source_id, revision, freshness, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![envelope.scan_id, src.source_id, src.revision, freshness, src.updated_at],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn latest_good_scan(
        &self,
        project_key: &str,
    ) -> Result<Option<ProtocolEnvelope<ScanReport>>, StorageError> {
        let json_opt: Option<String> = self
            .conn
            .query_row(
                "SELECT envelope_json FROM scans
                 WHERE project_key = ?1 AND is_latest_good = 1
                 ORDER BY created_at DESC LIMIT 1",
                [project_key],
                |row| row.get(0),
            )
            .optional()?;
        match json_opt {
            Some(raw) => read_snapshot(&raw).map(Some),
            None => Ok(None),
        }
    }

    pub fn get_scan(
        &self,
        scan_id: &str,
    ) -> Result<Option<ProtocolEnvelope<ScanReport>>, StorageError> {
        let json_opt: Option<String> = self
            .conn
            .query_row(
                "SELECT envelope_json FROM scans WHERE scan_id = ?1",
                [scan_id],
                |row| row.get(0),
            )
            .optional()?;
        match json_opt {
            Some(raw) => read_snapshot(&raw).map(Some),
            None => Ok(None),
        }
    }

    /// Last advisory scan per UTC day. Partial results give a lower bound
    /// only when at least one affected finding was actually observed.
    pub fn trend(&self, project_key: &str) -> Result<Vec<serde_json::Value>, StorageError> {
        let mut stmt = self.conn.prepare(
            "WITH daily AS (
               SELECT date(ended_at) AS day, complete, envelope_json,
                 row_number() OVER (PARTITION BY date(ended_at) ORDER BY rowid DESC) AS idx
               FROM scans WHERE project_key=?1 AND date(ended_at) >= date('now','-29 days')
                 AND mode IN ('offline_index','authorized_online')
                 AND status IN ('completed','incomplete'))
             SELECT day, complete,
               (SELECT count(*) FROM json_each(envelope_json, '$.payload.findings')
                WHERE json_extract(value, '$.evidenceState')='affected')
             FROM daily WHERE idx=1 ORDER BY day"
        )?;
        let rows = stmt.query_map([project_key], |row| {
            let day: String = row.get(0)?;
            let partial = !row.get::<_, bool>(1)?;
            let observed: u64 = row.get(2)?;
            let count = (!partial || observed > 0).then_some(observed);
            Ok(serde_json::json!({"label":day.get(5..).unwrap_or(&day),"count":count,"partial":partial}))
        })?;
        Ok(rows.collect::<Result<_,_>>()?)
    }

    pub fn list_scans(&self, project_key: &str) -> Result<Vec<StoredScanSummary>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT scan_id, project_key, status, mode, complete, is_latest_good, started_at, ended_at
             FROM scans WHERE project_key = ?1 ORDER BY rowid DESC",
        )?;
        let rows = stmt.query_map([project_key], |row| {
            Ok(StoredScanSummary {
                scan_id: row.get(0)?,
                project_key: row.get(1)?,
                status: row.get(2)?,
                mode: row.get(3)?,
                complete: row.get::<_, i64>(4)? != 0,
                is_latest_good: row.get::<_, i64>(5)? != 0,
                started_at: row.get(6)?,
                ended_at: row.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Removes older scans for `project_key` while always retaining `is_latest_good = 1` and
    /// at least `keep_latest` most recent scans. Never affects `advisory_cache`.
    pub fn apply_scan_retention(
        &mut self,
        project_key: &str,
        keep_latest: usize,
    ) -> Result<usize, StorageError> {
        let rows_deleted = self.conn.execute(
            "DELETE FROM scans
             WHERE project_key = ?1
               AND is_latest_good = 0
               AND scan_id NOT IN (
                 SELECT scan_id FROM scans
                 WHERE project_key = ?1
                 ORDER BY rowid DESC
                 LIMIT ?2
               )",
            params![project_key, keep_latest as i64],
        )?;
        Ok(rows_deleted)
    }

    /// Deletes a single project's database records only; never modifies project files or other projects.
    pub fn delete_project(&mut self, project_key: &str) -> Result<bool, StorageError> {
        let tx = self.conn.transaction()?;
        let affected = tx.execute("DELETE FROM projects WHERE project_key = ?1", [project_key])?;
        tx.execute("DELETE FROM settings WHERE key IN ('monitor:'||?1,'monitor-files:'||?1,'monitor-scan:'||?1)",[project_key])?;
        tx.commit()?;
        Ok(affected > 0)
    }

    pub fn put_cached_advisory(&mut self, entry: &CachedAdvisoryEntry) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO advisory_cache (cache_key, source_id, status, payload_json, source_modified, fetched_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(cache_key, source_id) DO UPDATE SET
               status = excluded.status,
               payload_json = excluded.payload_json,
               source_modified = excluded.source_modified,
               fetched_at = excluded.fetched_at",
            params![
                entry.cache_key,
                entry.source_id,
                entry.status,
                entry.payload_json,
                entry.source_modified,
                entry.fetched_at
            ],
        )?;
        Ok(())
    }

    pub fn get_cached_advisory(
        &self,
        cache_key: &str,
        source_id: &str,
    ) -> Result<Option<CachedAdvisoryEntry>, StorageError> {
        Ok(self
            .conn
            .query_row(
                "SELECT cache_key, source_id, status, payload_json, source_modified, fetched_at
                 FROM advisory_cache WHERE cache_key = ?1 AND source_id = ?2",
                params![cache_key, source_id],
                |row| {
                    Ok(CachedAdvisoryEntry {
                        cache_key: row.get(0)?,
                        source_id: row.get(1)?,
                        status: row.get(2)?,
                        payload_json: row.get(3)?,
                        source_modified: row.get(4)?,
                        fetched_at: row.get(5)?,
                    })
                },
            )
            .optional()?)
    }

    /// Clears advisory cache independently of scan history.
    pub fn clear_advisory_cache(&mut self) -> Result<usize, StorageError> {
        Ok(self.conn.execute("DELETE FROM advisory_cache", [])?)
    }

    /// Resets global application settings without removing project history or scans.
    pub fn clear_settings(&mut self) -> Result<usize, StorageError> {
        Ok(self.conn.execute("DELETE FROM settings", [])?)
    }

    /// Only one app instance may dispatch a given event for the current snapshot.
    pub fn claim_monitor_notice(&mut self, project:&str, scan:&str, files:bool, value:&str) -> Result<bool,StorageError> {
        let kind=if files {"files"} else {"scan"};
        let key=format!("monitor-{kind}:{project}");
        let count=self.conn.execute(
            "INSERT INTO settings (key,value_json,updated_at)
             SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM scans WHERE project_key=?4 AND scan_id=?5 AND is_latest_good=1)
             ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json,updated_at=excluded.updated_at
             WHERE json_extract(settings.value_json,'$.scan') != ?5",
            params![key,value,Utc::now().to_rfc3339(),project,scan])?;
        Ok(count==1)
    }

    pub fn set_setting(&mut self, key: &str, value_json: &str) -> Result<(), StorageError> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO settings (key, value_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET
               value_json = excluded.value_json,
               updated_at = excluded.updated_at",
            params![key, value_json, now],
        )?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, StorageError> {
        Ok(self
            .conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn save_consent_policy(
        &mut self,
        project_key: &str,
        destination: &str,
        scope_mode: &str,
        approved_keys: &BTreeSet<String>,
    ) -> Result<(), StorageError> {
        let now = Utc::now().to_rfc3339();
        let keys_json = serde_json::to_string(approved_keys)?;
        self.conn.execute(
            "INSERT INTO consent_policies (project_key, destination, scope_mode, approved_keys_json, updated_at, revoked_at)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL)
             ON CONFLICT(project_key, destination) DO UPDATE SET
               scope_mode = excluded.scope_mode,
               approved_keys_json = excluded.approved_keys_json,
               updated_at = excluded.updated_at,
               revoked_at = NULL",
            params![project_key, destination, scope_mode, keys_json, now],
        )?;
        Ok(())
    }

    pub fn get_consent_policy(
        &self,
        project_key: &str,
        destination: &str,
    ) -> Result<Option<StoredConsentPolicy>, StorageError> {
        let row: Option<(String, String, String, String, String, Option<String>)> = self
            .conn
            .query_row(
                "SELECT project_key, destination, scope_mode, approved_keys_json, updated_at, revoked_at
                 FROM consent_policies WHERE project_key = ?1 AND destination = ?2",
                params![project_key, destination],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()?;
        match row {
            Some((pk, dest, scope_mode, keys_json, updated_at, revoked_at)) => {
                let approved_keys: BTreeSet<String> = serde_json::from_str(&keys_json)?;
                Ok(Some(StoredConsentPolicy {
                    project_key: pk,
                    destination: dest,
                    scope_mode,
                    approved_keys,
                    updated_at,
                    revoked_at,
                }))
            }
            None => Ok(None),
        }
    }

    pub fn revoke_consent_policy(
        &mut self,
        project_key: &str,
        destination: &str,
    ) -> Result<bool, StorageError> {
        let now = Utc::now().to_rfc3339();
        let affected = self.conn.execute(
            "UPDATE consent_policies SET revoked_at = ?1, approved_keys_json = '[]', updated_at = ?1
             WHERE project_key = ?2 AND destination = ?3",
            params![now, project_key, destination],
        )?;
        Ok(affected > 0)
    }

    /// Exposes a raw connection reference strictly for storage integrity/rollback tests.
    pub fn raw_connection(&self) -> &Connection {
        &self.conn
    }

    /// Saves a scoped local risk review decision with a redacted audit entry.
    pub fn save_review_decision(&mut self, decision: &ReviewDecision) -> Result<(), StorageError> {
        let now = Utc::now().to_rfc3339();
        let status_str = serde_json::to_value(decision.status)?
            .as_str()
            .unwrap_or("accepted_risk")
            .to_string();
        let redacted = redact_audit_note(&decision.reason);
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO review_decisions (
                decision_id, project_key, workspace, ecosystem, canonical_package,
                package_version, advisory_id, status, reason, owner, created_at, expires_at, revoked_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT(decision_id) DO UPDATE SET
                status = excluded.status,
                reason = excluded.reason,
                owner = excluded.owner,
                expires_at = excluded.expires_at,
                revoked_at = excluded.revoked_at",
            params![
                decision.decision_id,
                decision.scope.project_key,
                decision.scope.workspace,
                decision.scope.ecosystem,
                decision.scope.canonical_package,
                decision.scope.package_version,
                decision.scope.advisory_id,
                status_str,
                decision.reason,
                decision.owner,
                decision.created_at,
                decision.expires_at,
                decision.revoked_at
            ],
        )?;
        tx.execute(
            "INSERT INTO review_decision_audit (decision_id, action, actor, timestamp, redacted_note)
             VALUES (?1, 'saved', ?2, ?3, ?4)",
            params![decision.decision_id, decision.owner, now, redacted],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn renew_review_decision(
        &mut self,
        decision_id: &str,
        new_expires_at: &str,
        actor: &str,
        now_iso: &str,
    ) -> Result<bool, StorageError> {
        let tx = self.conn.transaction()?;
        let affected = tx.execute(
            "UPDATE review_decisions SET expires_at = ?2, revoked_at = NULL WHERE decision_id = ?1",
            params![decision_id, new_expires_at],
        )?;
        if affected > 0 {
            tx.execute(
                "INSERT INTO review_decision_audit (decision_id, action, actor, timestamp, redacted_note)
                 VALUES (?1, 'renewed', ?2, ?3, ?4)",
                params![decision_id, actor, now_iso, format!("Renewed until {new_expires_at}")],
            )?;
        }
        tx.commit()?;
        Ok(affected > 0)
    }

    pub fn revoke_review_decision(
        &mut self,
        decision_id: &str,
        actor: &str,
        now_iso: &str,
    ) -> Result<bool, StorageError> {
        let tx = self.conn.transaction()?;
        let affected = tx.execute(
            "UPDATE review_decisions SET revoked_at = ?2 WHERE decision_id = ?1",
            params![decision_id, now_iso],
        )?;
        if affected > 0 {
            tx.execute(
                "INSERT INTO review_decision_audit (decision_id, action, actor, timestamp, redacted_note)
                 VALUES (?1, 'revoked', ?2, ?3, 'Decision revoked locally.')",
                params![decision_id, actor, now_iso],
            )?;
        }
        tx.commit()?;
        Ok(affected > 0)
    }

    pub fn list_review_decisions(&self, project_key: &str) -> Result<Vec<ReviewDecision>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT decision_id, project_key, workspace, ecosystem, canonical_package,
                    package_version, advisory_id, status, reason, owner, created_at, expires_at, revoked_at
             FROM review_decisions WHERE project_key = ?1 ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([project_key], |r| {
            let status_raw: String = r.get(7)?;
            let status: ReviewDecisionStatus =
                serde_json::from_str(&format!("\"{status_raw}\"")).unwrap_or(ReviewDecisionStatus::AcceptedRisk);
            Ok(ReviewDecision {
                decision_id: r.get(0)?,
                scope: ReviewDecisionScope {
                    project_key: r.get(1)?,
                    workspace: r.get(2)?,
                    ecosystem: r.get(3)?,
                    canonical_package: r.get(4)?,
                    package_version: r.get(5)?,
                    advisory_id: r.get(6)?,
                },
                status,
                reason: r.get(8)?,
                owner: r.get(9)?,
                created_at: r.get(10)?,
                expires_at: r.get(11)?,
                revoked_at: r.get(12)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn list_decision_audit(&self, decision_id: &str) -> Result<Vec<DecisionAuditEntry>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT decision_id, action, actor, timestamp, redacted_note
             FROM review_decision_audit WHERE decision_id = ?1 ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([decision_id], |r| {
            Ok(DecisionAuditEntry {
                decision_id: r.get(0)?,
                action: r.get(1)?,
                actor: r.get(2)?,
                timestamp: r.get(3)?,
                redacted_note: r.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }
}
