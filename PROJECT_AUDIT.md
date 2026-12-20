# Dependency Radar implementation audit

For the latest implementation gaps and hosted CI results, see [build 6 status](docs/STATUS.md). The counts below describe the original audit and its follow-ups.

**2026-12-19 · 12 confirmed application defects, all 12 corrected in the reviewed paths.** Critical 0 · High 3 · Medium 8 · Low 1 · Informational 0. These ratings describe errors in the scanner. The dependency findings in a project have their own severity distribution.

## Scope and method

The review follows the original [product workflow](docs/PRODUCT.md), [contracts](docs/CONTRACTS.md), [privacy boundaries](docs/PRIVACY.md) and the [56 assignments and receipts](docs/PARITY.md). The starting point on local main was the work through step 40 at `aaf3acb` plus the subsequent implementation, recorded through `ec84060`. The fixes below end at `05ea22d` with a test guard in `00d02fb`. The owner's later requirements take precedence for real-only desktop navigation, free access and contextual fix review. No new numbered task was created.

The audit traced the user journey from project selection to stored results, prioritization and comparison. Each item below has high confidence from source inspection and a regression test or a saved-data replay. A completed workflow receipt records work performed. The implementation and verification limits for each platform remain visible in the parity matrix.

**Architecture and trust boundaries.** React and TypeScript call the Tauri desktop bridge. The CLI and VS Code extension use the same Rust scanner. Discovery reads bounded files, parsers build an inventory, and the engine associates approved lookup keys with occurrences and routes. SQLite holds local history and project permissions. There is no account service. Live OSV access requires project approval and rechecks it on transport. Optional AI credentials are separate and session-only. Repository content, metadata, upstream responses and imported catalogs are untrusted. Only synthetic tests use test responses. The desktop verification used an existing project snapshot. No live advisory refresh, hosted AI request or publication was initiated for this audit.

## Confirmed defects and improvement checklist

### High

**F-001 · False lockfile resolution · Comparison reliability · Verified**
[compare_scans](crates/core/src/compare.rs#L42), step 23. A matching target without paths fell through to resolved. The same happened when a package was excluded under otherwise complete coverage. Users could close an active finding. Tests reproduced both false resolutions.

- [x] Step 1. Use finding identity independently of route availability. Guard against unchecked package entries, unverified evidence and disappearing matches on unchanged versions. Preserve explicit withdrawals. Commit `6a26fd1`.
- [x] Step 2. Run core comparison tests. An affected flat inventory stays open, an excluded or unchanged version without confirming evidence is unverified, and a new pathless finding is introduced.

**F-002 · Incorrect patch branch · Remediation accuracy · Verified**
[collect_fixed_versions](crates/core/src/planner.rs#L108), steps 14 and 22. Same-name records in a different ecosystem and fixes for a different affected interval entered the candidate set. Developers could choose an irrelevant upgrade.

- [x] Step 1. Require the matching ecosystem, package and SEMVER interval covering the affected versions. Derive candidates again when loading saved records. Show a single target only when unambiguous. Commit `e47fc28`.
- [x] Step 2. Run [branch_fixes](crates/core/tests/branch_fixes.rs). Only 1.2.4 survives the 1.2.4, 1.2.5 and 2.1.0 case. Other version schemes remain intentionally conservative.

**F-003 · False negative in the overview · Presentation reliability · Verified**
[OverviewView](apps/desktop/src/views/OverviewView.tsx#L96) and [status bar](apps/desktop/src/App.tsx#L565), steps 18 and 21. A complete inventory with a confirmed hit and zero paths displayed two contradictory clean messages. A score of zero was also missing from the chart when no unknown scores existed.

- [x] Step 1. Check confirmed findings before empty-state text. Render the None and Unknown bands independently. Commit `da930bf`.
- [x] Step 2. Run the flat inventory case in [DemoWorkflow](apps/desktop/src/DemoWorkflow.test.tsx). The zero-score match appears under None and neither clean message appears.

### Medium

**F-004 · All vector scores shown as Unknown · Triage accuracy · Verified**
[OSV ingestion](crates/advisory/src/osv/details.rs#L181), [score_for](crates/core/src/severity.rs#L7) and [severity](apps/desktop/src/views/evidence.ts#L6), steps 14 and 21. The old numeric parser could not read vector strings. A real snapshot contained valid vectors for all 88 findings. Users lost prioritization across the dashboard, filters and inspector.

- [x] Step 1. Derive local CVSS 3.0, 3.1 and 4.0 base scores on ingestion and v1 reads. Preserve the raw records and source order. Use consistent numeric bands in the UI. Commits `b9aa365`, `9b004e5`.
- [x] Step 2. Run advisory, storage and desktop tests and replay the earlier snapshot locally. All 88 primary scores are classifiable without a fresh network request. A missing or unsupported score still has an explicit unknown state.

**F-005 · Dropped partial pages and repeated detail requests · Reliability and performance · Verified**
[Live::query_keys](crates/engine/src/live.rs#L44) and [scan_with_progress](crates/engine/src/scan.rs#L420), steps 13–14. A failed later page discarded valid prior hits in the adapter. The engine fetched the same ID repeatedly across keys. This hid evidence and added avoidable network work.

- [x] Step 1. Keep partial IDs, record failed coverage and fetch each distinct ID once per scan. Keep withdrawal evidence separate from open hits. Commit `fa39842`.
- [x] Step 2. Run the batch replay and [scan_consent](crates/engine/tests/scan_consent.rs) tests. Two versions share one detail request and the failed page still blocks a complete result.

**F-006 · Package versions collided and pending routes looked confirmed · Count accuracy · Verified**
[scan_with_progress](crates/engine/src/scan.rs#L516), steps 02 and 14. Two packages at 1.0.0 counted as one affected version. Missing advisory detail also contributed to confirmed occurrence and path counts.

- [x] Step 1. Count by ecosystem, canonical package and version. Keep pending hits visible with unknown paths. Commit `05ea22d`.
- [x] Step 2. Run the version count case in scan_consent. Both identities count. When both details are unavailable, the result has two unknown routes and zero confirmed routes.

**F-007 · Selection switched advisories · Inspector accuracy · Verified**
[App.onPick](apps/desktop/src/App.tsx#L680), steps 20–22. A package with multiple advisories could open the first advisory after the user picked another, so the fix review concerned the wrong issue.

- [x] Step 1. Display the identifier and carry the selected finding through graph inspection and fix review. Commit `c60faf1`.
- [x] Step 2. Run the multiple-advisory test in DemoWorkflow. Selecting the second row preserves its ID and review context.

**F-008 · Inventory gaps counted as unsuccessful queries · Coverage accuracy · Verified**
[lookupCounts](apps/desktop/src/views/evidence.ts#L35) and [coverage denominator](crates/engine/src/scan.rs#L645), steps 12 and 18. Missing manifest references inflated the apparent public query count and the previous drill-down failed to explain exclusions. Users could retry successful requests for an unrelated file issue.

- [x] Step 1. Separate unresolved references, excluded origins, pending permissions and failed requests in fresh scans and legacy views. Commit `f93a6de`.
- [x] Step 2. Run ProjectsOverview and scan_consent. One checked key plus a missing reference is one of one. Exclusions expose the recorded reason.

**F-009 · Partial history disappeared · Storage and trend accuracy · Verified**
[Storage::trend](crates/storage/src/lib.rs#L381), steps 11 and 18. A partial snapshot with confirmed hits left the trend empty. This obscured evidence needed for follow-up.

- [x] Step 1. Retain confirmed daily minima, label partial observations and break the series at unverified points. Commit `971832e`.
- [x] Step 2. Run the engine portfolio tests. Partial observations carry their lower bound. Empty unknown coverage cannot imply a verified zero.

**F-010 · Workspace and KEV filters used constants · Triage accuracy · Verified**
[findingRows](apps/desktop/src/App.tsx#L218) and [FindingsTable](packages/ui/src/findings/FindingsTable.tsx#L49), steps 16, 21 and 54. Every row used the root workspace and a negative KEV flag even after importing a catalog. A filtered review could silently omit relevant issues.

- [x] Step 1. Share workspace extraction with Overview. Match the session catalog by ID or alias, identify stale results and disable the filter until a catalog is loaded. Commit `d287b0f`.
- [x] Step 2. Run DemoWorkflow, FindingsInspector and Portfolio. A non-root workspace and stale alias match survive navigation and filtering.

**F-011 · Installed evidence lost · Local scan accuracy · Verified**
[scan_with_progress](crates/engine/src/scan.rs#L541), [observer](crates/local/src/drift.rs#L35) and [ProjectsHome](apps/desktop/src/views/ProjectsHome.tsx#L113), step 10. Desktop passed false for every scan. Even an explicit check with a mismatched version produced NotChecked on the finding. A missing name could also appear matched.

- [x] Step 1. Add an opt-in on project opening, pass it through rescan and display the observed metadata. Keep mismatches independent of lockfile state. Require readable package identity and prevent mismatched names from inheriting public lookup identity. Commit `ba500b5`.
- [x] Step 2. Run local_drift, scan_consent and ProjectsOverview tests. Missing, unreadable and mismatched metadata stay distinct, drift survives grouping and the observed version is absent from approved outbound keys.

### Low

**F-012 · Stale completion message during refresh · Feedback reliability · Verified**
[renderMainContent](apps/desktop/src/App.tsx#L594), steps 12 and 18. While a new job ran, previous completion and approval controls remained visible alongside progress.

- [x] Step 1. Hide stale overview and portfolio actions while the active job reports progress. Preserve cancel and settings access. Commit `3fdd497`.
- [x] Step 2. Run ProjectsOverview with a pending rescan. The progress bar is present, previous completion and consent messages are absent and cancellation rejects late responses.

## Verification and release limits

macOS arm64, Rust 1.100.1, Node 22.24.0, pnpm 10.8.1. The initial targeted failures are documented above. ESLint also rejected a non-null assertion in the advisory selection test. An explicit baseline guard replaced it before the final JS checks.

| Executed check | Result |
|---|---|
| `cargo test --locked --offline --workspace` | 106 passed, zero failures or ignored tests, including 5,000-node debug topology exercises |
| `cargo clippy --locked --offline --workspace --all-targets -- -D warnings` | Passed |
| `pnpm check:contracts`, `pnpm typecheck`, `pnpm lint:js`, `pnpm test:js`, `pnpm build:web` | Passed. 36 desktop, 7 VS Code and 4 contract tests |
| `node tools/test-flow.mjs`, `node tools/flow.mjs check`, `node tools/flow.mjs next` | Recovery tests passed. All 56 records closed |
| Release CLI `ci --input` on a temporary private copy of a stored envelope | Expected incomplete exit 3. All 88 primary scores classified. No stored envelope rewrite |
| Rebuilt native app → View saved | 990 dependencies, 88+ open findings, 4 Critical, 44 High, 34 Medium, 6 Low and zero Unknown among known hits. 83 findings have a candidate. No upgrade was attempted |
| `node tools/notices.mjs`, `node tools/package-cli.mjs`, `node tools/package-vsix.mjs`, `node tools/package-macos.mjs` | Built all local artifacts. Checked SHA-256, strict ad hoc signature after extraction, archive contents and identical CLI bytes. Isolated A–D and 13 adapter fixture replays passed |

The saved run had **526 of 526** approved keys checked and no failed requests. Seven manifest references lacked a matching Yarn resolution and six pnpm entries had unverified origins. The plus sign marks a lower bound. Running more requests against the same approved keys cannot establish missing local evidence. The app retained those gaps. Stored observations establish the state at scan time only.

**Review coverage.** Reliability and trust boundaries were traced through real desktop scans, saved evidence, OSV consent, patch selection and comparison. Performance sampling covered duplicate loads and the debug topology tests. Maintainability checks covered shared score derivation, the versioned contract, lint and progress recovery. Security review was limited to the defensive data paths above. No formal security assessment, independent license review, external service uptime test, release-mode p95 measurement or cross-platform certification is implied.

## Follow-up verification and open gates

The owner requested implementation of the five remaining audit groups. The following evidence supersedes the earlier checklist. Verification on this host distinguishes tested product behavior from release sign-off.

- [x] **13–17 and 22–23.** Replayed multiple revisions against a common baseline, unique and ambiguous aliases, a canceled cache refresh and stale offline revision. The original comparison incorrectly collapsed three identities into one. Compare now retains distinct identities. Candidate review lists the immediate parent, requested range, kind and file. Unsupported syntax requires manual review. See `45230ac` and `46da62c`.
- [x] **24–28.** Wired decisions, renewal, revocation and redacted history to SQLite. Verified the UI save/load contract and a separate on-disk reopen test. Tested file changes, deletion, debounce, cancellation, approval revocation and cold startup. Enabled open-project polling and optional daily approved refresh with in-app notices. Native AX exposed decision status, owner and date, and Cmd+K focused dependency search. Monitoring was off by default. See `27a6cf5`, `f80cc9e` and `67b3ed1`.
- [x] **32–39.** Added explicit OS vault transfers and seven opt-in AI actions using reviewed stored evidence. Tested provider adapters, origin binding, rejection and cancellation offline. A provider action change invalidates the preview. Added real editor inventory comparisons and parent details. Installed and removed the VSIX and restored the previous local build in an isolated VS Code profile, verifying installed code bytes. See `040294e`, `33ea48b`, `eb1aa3a` and `cc0d7b8`.
- [x] **42–54.** Ten adapter tests include jointly discovered npm and JVM inputs, nested Go workspace replacement, a missing member, a separate sibling and unreachable graph nodes. Tested imported KEV and EPSS dates, stale zero scores, absent scores and future catalogs. See `66b0e21` and `99b3034`.
- [x] **55–56, local arm64.** The release p95 stayed below 512 ms on all three 5,000-node topologies. Supplemental notices cover all 17 previously missing entries, including nonstandard license filenames. Pinned workflow actions and validated YAML and checksums locally. Rebuilt, extracted and verified CLI, VSIX and app. See `baec21e`, `0dd8efd`, `0e172d0` and [release matrix](docs/RELEASE-MATRIX.md).

The follow-up run passed 115 Rust and 54 JS/TS tests, strict Clippy, type checking, ESLint, contracts and the web build. The release benchmark emitted a debug-strip tool warning. Release artifacts were stripped with the native tool and signed ad hoc. The desktop still displayed the 88 saved findings and 526 checked keys. No project data was sent to an AI provider.

- [ ] **External verification.** The owner permitted temporary storage testing only. No native vault entry was accessed. One DeepSeek test in the prior build returned an unsuccessful status with no confirmed stored key. No retry or hosted generation was attempted. A separate credentialed test would need owner authorization.
- [ ] **Native and release sign-off.** Cursor was absent. Windows, Linux and Intel macOS builds, independent screen-reader output, clean-host installation, external license and brand review, signing, notarization, hosted workflows, a real pilot and independent privacy review remain unverified. No release or upload is authorized.
- [ ] **Limits.** Changed online inputs pause automatic refresh for manual review. Notifications are in-app. The editor compares local inventory only. Offline history and cache replay do not establish live OSV uptime. Full Go resolution still needs a supplied build list. No claim of arbitrary ecosystem solver parity is made.

## Project source and Dock follow-up

The latest build passed 118 offline Rust tests and 56 JS/TS tests. The separately enabled GitHub import test read the actual default-branch manifest in a public repository, loaded the saved snapshot in memory and made no OSV request. Negative cases cover invalid repository origins, traversal, links, partial trees, cancellation, and mismatched stored identities. The new Project view groups local folders and GitHub repositories, expands nested manifests and retains project-scoped approval. A native window exposed the Project menu and both source choices. The macOS bundle embeds the verified icon resource and sets it at startup. The live Dock inspection timed out. The read-only DMG passed native verification. See the [release matrix](docs/RELEASE-MATRIX.md) for current artifacts.

## Build 4 upgrade review

The five remediation follow-ups are implemented in [the package planner](crates/core/src/planner/package.rs), [target verification](apps/desktop/src-tauri/src/upgrades.rs), [Review fixes](apps/desktop/src/views/UpgradePlanView.tsx) and [assistant evidence](apps/desktop/src-tauri/src/assistant.rs). Replaying the prior 88 findings grouped 89 CVE IDs across 32 packages and 40 locked versions. Of 39 candidate rows, 23 met all recorded parent ranges and 16 were blocked. One release had no supported target. Independent local comparison against node-semver agreed on 93 checks. Multiple locked versions can lead to the same target. These counts are different from the previous per-advisory totals.

The 34 distinct proposed versions were not sent to OSV. Affected parents and missing evidence remain visible. No recommendation is issued until the exact target passes a complete current recheck with compatible parent constraints. Registry availability, integration tests, deployed behavior and hosted AI calls remain separate checks.
