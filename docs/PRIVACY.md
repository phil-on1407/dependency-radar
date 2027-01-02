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
| Network preview on macOS | Local socket counters and numeric peers for verified processes owned by the console user | Off at launch, explicit permission for each session |

Show exact destinations and fields. Apply authorization in the trusted backend for manual and scheduled actions. Reject raw filenames, local paths, private names, git URLs, tokens, integrity strings and source text at outbound boundaries. An unscoped public-looking name is insufficient proof. Separate profiles by project and provider. Revoke pending permissions promptly. A model or scanned project cannot change an endpoint or grant permission.

Keep logs minimal, avoid logging HTTP bodies or raw errors, use a stable error category and synthetic correlation IDs. Store local project paths separately from portable evidence with restrictive permissions. Add project removal, user-controlled cache/history clearing and a retention explanation. Do not promise secure erasure of filesystem backups. Use no analytics, tracking pixels or external fonts in a local-only session.

Test with fake markers in paths, secret stores, metadata, headings and reference URLs. Capture all outgoing transports, stdout, stderr, exports, logs and application state. Assert no secret appears. Render untrusted strings as text and validate all external and file links in native code. Test denied permission, interrupted writes, offline mode and revoked consent.

## Verified data flow (step 12)

1. `crates/local::discover_repository` reads only approved manifest/lockfile names under the canonicalized root handle. It skips VCS folders, `node_modules`, build output, `.env*`, keys, and escaping symlinks.
2. `crates/parsers::parse_npm_workspace_lockfiles` parses approved files purely as data and classifies sources conservatively (`registry.npmjs.org` only = `public_registry`).
3. `crates/core::consent::authorize_outbound_keys` enforces per-project, per-destination HTTPS allowlisting (`https://api.osv.dev`) before any lookup call. Private, local, git, unknown, revoked, and unseen public keys are blocked in Rust.
4. `crates/storage::Storage` keeps host paths in `local_root_mappings`, separate from portable `scans` envelopes, with `0600` Unix permissions. Demo fixture scans are rejected from real project history.
5. `crates/engine/tests/scan_consent.rs` verifies local-only zero egress, canary isolation (`CANARY_SECRET_PATH`, `@private-canary/secret-pkg`, `CANARY_ENV_TOKEN`), unseen-package blocking, and zero requests after revocation.

## Additional data boundaries

Python pylock files use the same read limits as other lockfiles. The reader never follows a source path or fetches a distribution. It retains a local digest of source and marker fields in the occurrence identity. Raw artifact URLs, source paths and hashes stay out of scan results. An eligible PyPI key requires an exact version without a local suffix and at least one distribution. Every wheel and source distribution must use `https://files.pythonhosted.org/packages/` without a path override. An explicit index must match `https://pypi.org/simple` with an optional trailing slash. Only the ecosystem, normalized name and version can enter an approved query. These checks do not authenticate the lock or the artifacts.

Reports and the CLI read the selected CycloneDX JSON locally. The comparison returns the artifact label, generation time, counts, graph status and package URL differences. It does not follow references or send build data to a provider. Build-only package names may be private. Review results before sharing them.

The shared readers only receive allowlisted dependency files. Go checksums and POM requests cannot establish a selected release. NuGet restore assets require a separate explicit input. No loader, package manager, build tool or project hook runs during scanning.

The local OSV index accepts one user-selected JSON envelope or gzip stream per import. SHA-256 binds review to import and cannot authenticate the publisher. SQLite stages each generation in a transaction and rejects incomplete feeds, future dates, unsafe archives, changed digests and excessive expansion. The latest import for each ecosystem remains active. Up to two older imports per ecosystem share the 128 MiB feed budget with active data. Clearing the index removes all generations logically. Storage backups may persist.

The desktop coverage preview requests local feed status without sending project keys. The engine opens the required generations in one read transaction, verifies their digests and retains records for eligible packages. Missing and stale data cannot trigger a network request or a switch to an older import. The offline scan uses an in-process lookup and rejects a second lookup client. The cached target review is tied to the active digest for the package's own ecosystem.

In Settings, removing an ecosystem compares its reviewed list of digests with all retained generations in a single write transaction. Any change requires a new review. Saved scans and other ecosystems remain intact. Index scans open SQLite read-only. The editor accepts an existing local index from a native picker for one trusted scan. It rejects workspace-owned locations, ignores command arguments and passes the selected path directly to the bundled CLI without a shell. No approval, provider credential or online fallback is involved.

Local JS/TS review runs only through the Usage command or explicit inspector action. It visits at most 10,000 entries, 1,000 files, 256 KiB per file, about 16 MiB total and 2,000 references with a ten-second syntax budget. Symlinks, ignored directories and sensitive filenames are skipped. Results contain relative filenames, line numbers and evidence kinds. Dynamic imports are unattributed. Static evidence and manual precondition confirmation disappear when cleared or when selection changes. No source text enters reports, history or advisory requests.

## Network preview in 1.2

The Network tab checks whether macOS provides the system sampler. Nothing is sampled until the user selects **Start monitoring** and **Allow this session**. Only the main window can start or control the worker. Repository scans, AI settings and file monitoring cannot grant this permission. The preview is unavailable on other platforms.

The worker runs the system `/usr/bin/nettop` with fixed numeric, single-snapshot options and no shell. Raw rows from the operating system may include other users. Rust discards unverified owners and other users before aggregation. It checks the real and effective UID and identifies each process by PID and start time. Process display names come from the operating system. Local socket addresses remain in the worker for matching successive observations. Only aggregate byte counts, numeric peer addresses and ports, transport, process identity, timing, gaps and review hints enter the Network view.

The observer performs no name lookups, remote enrichment, payload inspection or blocking. Process names and IPs can still reveal private activity. Network evidence is excluded from logs, SQLite, exports, dependency findings, AI prompts and persistent settings. A separate, previously authorized project refresh may run independently.

**Pause** suspends sampling and lets retained data age out. **Resume** takes a new baseline. The newest observation bins cover up to 15 minutes in memory. The session also tracks skipped counts and dismissed hint identifiers until it ends. **Stop and clear** ends the worker and discards the session. Window closure, reload, a console user switch, sampling failure, a long clock interruption or a lost interface also ends it. No helper is installed at login. Do not share screenshots of real sessions without reviewing names and addresses.

## Project notifications

File monitoring, daily refresh and system notices default to off. Native notifications require a project preference. macOS requests notification authorization only on opt-in. Windows and Linux may suppress delivery through system preferences. The Rust process constructs generic event text and counts. No source, package, advisory ID, path or credential is displayed outside the app. A local copy remains available when delivery fails. Muting suppresses both channels, leaving the scan schedule unchanged. SQLite retains the last notice per project and event type to prevent repeats. Removing a project or clearing settings removes this state.

## Build 7 data paths

- A prepared online scan can reuse successful OSV batches for 24 hours within the approved project. Detail reuse requires a matching upstream modification timestamp. Explicit refresh bypasses the cache. Failed refreshes keep previous IDs separate from partial hits. Revocation is checked before each request.
- The CLI reads an external reviewed OSV policy or a one-time policy from stdin. The editor passes only the approved public keys to the local CLI. The network destination remains fixed. Inventory-only scans do not acquire an online client.
- Full catalog downloads take a source and an approved origin. The CISA mirror uses a fixed path on raw.githubusercontent.com. FIRST scores use dated files on epss.empiricalsecurity.com. A missing daily file can fall back to the previous UTC date. Neither download includes project data.
- An optional editor explanation passes scan evidence to the bundled CLI locally. The same public-finding selector and grounded action validator serve desktop and editor. A separate editor key is read only after approval, then passed through a private stdin pipe. No key is placed in argv, a file or the preview. Local inference accepts no provider key.
- Reports are regenerated from stored scans and checked against the preview before opening a native save dialog. Relative paths, scoped decisions and comparison history require separate choices. Reviewer names and notes are omitted. Replacement lockfiles are read locally without modifying the saved scan or the project.

## Project scan progress

Desktop open and refresh use a dedicated IPC channel for each scan. Events carry only stable request and scan IDs, sequence, stage, numeric counts and a fixed status message. UI selection, saved history and live results reject sample data or a mismatched project. A real project scan has no demo fallback. OSV permission is scoped to a reviewed list for the selected project. Saving a provider key cannot authorize public advisory lookup or trigger a scan.

## Post-audit integrations

Review decisions persist in local SQLite and use project, workspace, ecosystem, package, exact version and advisory scope. They are excluded from AI requests. The open-project monitor reads bounded, previously observed input files only. New permissions cannot be granted by a timer. Changed inputs pause scheduled online refresh. Project switches stop the previous checks. Local EPSS and KEV imports stay in the current session.

OS credential vault access is user initiated. Session-only storage is the default. Optional AI actions rebuild a minimal evidence request from a saved public occurrence, compare the reviewed preview to the current request, and discard canceled results. The request omits project names, parent names, paths, code, review notes and raw advisories. Once a request leaves the app, cancel cannot recall it.

## Explicit public GitHub imports

The GitHub tab is separate from the local folder workflow. Only a user-initiated import or manual refresh of a GitHub project can request its default-branch tree from api.github.com. The transport is anonymous, blocks redirects and builds blob requests from validated object IDs. It ignores repository-provided URLs. The same dependency filename allowlist and ignored directories apply. No checkout or target execution occurs. Tree responses are capped at 16 MiB and selected inputs at 50 files and 64 MiB total. Incomplete downloads fail before snapshot promotion.

The stored mapping for a GitHub project holds its canonical public URL and uses a separate identity from local folders. Saved views remain offline. Refreshing an approved online scan can additionally send only previously approved keys to OSV. Automatic scheduled refresh, folder relocation and usage review are unavailable on this source.

## Add and Scan

Adding a project stores its location and prepares an in-memory inventory. This step does not grant OSV approval or write a scan snapshot. Public GitHub imports still need the explicitly requested repository download. In online mode the Scan button authorizes the public versions shown in the preview. The backend checks the preparation ID, project mapping and exact list before creating the scoped permission. Offline mode takes no approved outbound list. Editing the target after adding does not change the prepared inventory. Use Scan… again to reread the inputs before selecting a source.

The desktop can read older inventory-only snapshots. A manual vulnerability check is needed to obtain advisory evidence. Project tree choices live only for the current UI session. The scanner omits top-level examples, fixtures and dist-local from the parent inventory and reports those scope exclusions.

## Candidate rechecks

Opening Review fixes derives a plan from a saved scan locally. A target version is a new lookup identity even when the locked package was approved. The user explicitly approves the displayed list for one action. Rust recomputes it from public occurrences in the latest saved scan and rejects any mismatch. OSV requests reuse the revocable project transport and require the existing grant for the original locked versions. The action never adds targets to that grant. Offline rechecks use the local index only.

The latest review is held in memory for up to 15 minutes. The optional assistant receives scoped public advisory IDs, aggregate compatibility and check results. No parent names, raw ranges, source paths or review decisions are included. Only verified compatible candidates may be sent as upgrade targets.

## Dependencies inspector

The toolbar project selector reads local snapshots. A project prompt covers confirmed public findings across the selected scan regardless of view filters. It excludes the project name and non-shareable records. Review the public package names, versions, constraints and advisory links before pasting the prompt into any external tool. Selecting a confirmed affected public dependency generates a local draft scoped to the scan and occurrence. It omits source text, local paths, private parents, raw advisory descriptions and credentials. Clipboard writes require a user click. No prompt is sent to a provider by this feature. The native link handler builds a fixed HTTPS NVD or OSV URL from a validated advisory identifier only when the user opens a link.
