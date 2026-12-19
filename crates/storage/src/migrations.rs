use rusqlite::Connection;

use crate::StorageError;

pub const CURRENT_SCHEMA_VERSION: i64 = 3;

const MIGRATION_0001_INITIAL: &str = r#"
CREATE TABLE IF NOT EXISTS projects (
    project_key TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS local_root_mappings (
    project_key TEXT PRIMARY KEY REFERENCES projects(project_key) ON DELETE CASCADE,
    local_root_path TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS scans (
    scan_id TEXT PRIMARY KEY,
    project_key TEXT NOT NULL REFERENCES projects(project_key) ON DELETE CASCADE,
    status TEXT NOT NULL,
    mode TEXT NOT NULL,
    complete INTEGER NOT NULL,
    is_latest_good INTEGER NOT NULL DEFAULT 0,
    started_at TEXT NOT NULL,
    ended_at TEXT NOT NULL,
    created_at TEXT NOT NULL,
    envelope_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_scans_project_created ON scans(project_key, created_at DESC);

CREATE TABLE IF NOT EXISTS source_provenance (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    scan_id TEXT NOT NULL REFERENCES scans(scan_id) ON DELETE CASCADE,
    source_id TEXT NOT NULL,
    revision TEXT,
    freshness TEXT NOT NULL,
    updated_at TEXT
);

CREATE TABLE IF NOT EXISTS consent_policies (
    project_key TEXT NOT NULL REFERENCES projects(project_key) ON DELETE CASCADE,
    destination TEXT NOT NULL,
    scope_mode TEXT NOT NULL,
    approved_keys_json TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    revoked_at TEXT,
    PRIMARY KEY (project_key, destination)
);

CREATE TABLE IF NOT EXISTS advisory_cache (
    cache_key TEXT NOT NULL,
    source_id TEXT NOT NULL,
    status TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    source_modified TEXT,
    fetched_at TEXT NOT NULL,
    PRIMARY KEY (cache_key, source_id)
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
"#;

pub fn apply_migrations(conn: &mut Connection, now_iso: &str) -> Result<i64, StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL
        );",
    )?;

    let current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;

    if current > CURRENT_SCHEMA_VERSION {
        return Err(StorageError::UnsupportedSchemaVersion {
            found: current,
            supported: CURRENT_SCHEMA_VERSION,
        });
    }

    if current < 1 {
        let tx = conn.transaction()?;
        tx.execute_batch(MIGRATION_0001_INITIAL)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, name, applied_at) VALUES (1, '0001_initial', ?1)",
            [now_iso],
        )?;
        tx.commit()?;
    }

    if current < 2 {
        let tx = conn.transaction()?;
        tx.execute_batch(MIGRATION_0002_PROJECT_PREFS)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, name, applied_at) VALUES (2, '0002_project_prefs', ?1)",
            [now_iso],
        )?;
        tx.commit()?;
    }

    if current < 3 {
        let tx = conn.transaction()?;
        tx.execute_batch(MIGRATION_0003_REVIEW_DECISIONS)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, name, applied_at) VALUES (3, '0003_review_decisions', ?1)",
            [now_iso],
        )?;
        tx.commit()?;
    }

    Ok(CURRENT_SCHEMA_VERSION)
}

const MIGRATION_0002_PROJECT_PREFS: &str = r#"
CREATE TABLE IF NOT EXISTS project_preferences (
    project_key TEXT PRIMARY KEY REFERENCES projects(project_key) ON DELETE CASCADE,
    scan_mode TEXT NOT NULL DEFAULT 'local_only',
    filters_json TEXT NOT NULL DEFAULT '{}',
    updated_at TEXT NOT NULL
);
"#;

const MIGRATION_0003_REVIEW_DECISIONS: &str = r#"
CREATE TABLE IF NOT EXISTS review_decisions (
    decision_id TEXT PRIMARY KEY,
    project_key TEXT NOT NULL REFERENCES projects(project_key) ON DELETE CASCADE,
    workspace TEXT NOT NULL,
    ecosystem TEXT NOT NULL,
    canonical_package TEXT NOT NULL,
    package_version TEXT NOT NULL,
    advisory_id TEXT NOT NULL,
    status TEXT NOT NULL,
    reason TEXT NOT NULL,
    owner TEXT NOT NULL,
    created_at TEXT NOT NULL,
    expires_at TEXT,
    revoked_at TEXT
);

CREATE TABLE IF NOT EXISTS review_decision_audit (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    decision_id TEXT NOT NULL REFERENCES review_decisions(decision_id) ON DELETE CASCADE,
    action TEXT NOT NULL,
    actor TEXT NOT NULL,
    timestamp TEXT NOT NULL,
    redacted_note TEXT NOT NULL
);
"#;
