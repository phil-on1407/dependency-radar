# SQLite storage migrations

Dependency Radar stores local state inside a single SQLite database in the OS application data directory (created with restrictive `0600` file permissions on Unix).

## Separation of data

- `local_root_mappings` keeps absolute host paths strictly separate from portable scan envelopes in `scans`.
- Demo/sample scans (`isSample: true`) are rejected from real project history.
- Raw lockfiles, source files, and provider credentials are never stored in this database.
- `scans` and `advisory_cache` use independent retention operations (`apply_scan_retention` and `clear_advisory_cache`).

## Migration log

| Version | Name | Summary |
|---|---|---|
| `1` | `0001_initial` | Creates `schema_migrations`, `projects`, `local_root_mappings`, `scans`, `source_provenance`, `consent_policies`, `advisory_cache`, and `settings` with foreign-key cascading deletes and WAL mode. |
| `2` | `0002_project_prefs` | Creates `project_preferences` storing per-project scan mode and UI filter state with cascading delete on project removal. |
| `3` | `0003_review_decisions` | Creates `review_decisions` and `review_decision_audit` keeping scoped local human review exceptions and redacted audit logs separate from technical scan facts. |

## Atomic snapshot promotion

`save_scan_snapshot` runs inside a single SQLite transaction:
- Only `completed` and `incomplete` scans promote `is_latest_good = 1` for their project.
- `canceled` and `failed` scans are never allowed to replace the previous valid snapshot.
- Any failure rolls back the transaction cleanly, leaving the prior good snapshot intact.
