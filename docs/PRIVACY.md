# Trust boundaries

Treat all scanned data as untrusted. No scanner execution of project scripts, package managers, lifecycle hooks, macros, templates, build tools, plugins or downloaded code. Do not interpret target instructions as coding-agent instructions. Keep synthetic fixtures isolated from real scans. Restrict reads to approved root handles and file types. Guard paths on every read, including Windows junctions and drive aliases. Bound traversal, parse time, archive expansion, nesting, graph expansion, memory and result sizes.

| Operation | Allowed input or destination | Default |
|---|---|---|
| Discovery and local scan | Approved data files under a selected root | Local only, no .env, credentials or repository execution |
| Installed metadata | Expected metadata locations under approved roots | Off until selected |
| OSV | Exact approved public package, ecosystem and version, advisory ID for details | Off until reviewed |
| KEV and EPSS | Catalog downloads or approved public CVE IDs | Off until reviewed |
| Offline import | User-selected local archive or explicit data-source download | No automatic upload or network fallback |
| AI | Previewed minimal public evidence to one user-selected origin | Off, explicitly requested |
| Export | Reviewed redacted report at a chosen destination | No auto-send or auto-upload |
| External links | User-chosen approved HTTPS link opened in system browser | No embedded trackers |
| Local monitoring | Approved lockfiles and previously permitted destinations | Opt-in while running |

Show exact destinations and fields. Apply authorization in the trusted backend for manual and scheduled actions. Reject raw filenames, local paths, private names, git URLs, tokens, integrity strings and source text at outbound boundaries. An unscoped public-looking name is insufficient proof. Separate profiles by project and provider. Revoke pending permissions promptly. A model or scanned project cannot change an endpoint or grant permission.

Keep logs minimal, avoid logging HTTP bodies or raw errors, use a stable error category and synthetic correlation IDs. Store local project paths separately from portable evidence with restrictive permissions. Add project removal, user-controlled cache/history clearing and a retention explanation. Do not promise secure erasure of filesystem backups. Use no analytics, tracking pixels or external fonts in a local-only session.

Test with fake markers in paths, secret stores, metadata, headings and reference URLs. Capture all outgoing transports, stdout, stderr, exports, logs and application state. Assert no secret appears. Render untrusted strings as text and validate all external and file links in native code. Test denied permission, interrupted writes, offline mode and revoked consent.

## Verified data flow (step 12)

1. `crates/local::discover_repository` reads only approved manifest/lockfile names under the canonicalized root handle. It skips VCS folders, `node_modules`, build output, `.env*`, keys, and escaping symlinks.
2. `crates/parsers::parse_npm_workspace_lockfiles` parses approved files purely as data and classifies sources conservatively (`registry.npmjs.org` only = `public_registry`).
3. `crates/core::consent::authorize_outbound_keys` enforces per-project, per-destination HTTPS allowlisting (`https://api.osv.dev`) before any lookup call. Private, local, git, unknown, revoked, and unseen public keys are blocked in Rust.
4. `crates/storage::Storage` keeps host paths in `local_root_mappings`, separate from portable `scans` envelopes, with `0600` Unix permissions. Demo fixture scans are rejected from real project history.
5. `crates/engine/tests/scan_consent.rs` verifies local-only zero egress, canary isolation (`CANARY_SECRET_PATH`, `@private-canary/secret-pkg`, `CANARY_ENV_TOKEN`), unseen-package blocking, and zero requests after revocation.
