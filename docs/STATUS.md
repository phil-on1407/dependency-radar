# Dependency Radar status

Reviewed 2026-12-20 against [main at 5c09eb2](https://github.com/phil-on1407/dependency-radar/commit/5c09eb2b271f38531fb3a72737a17fe25e564f66), desktop 0.1.0 build 6.

**Ready for local evaluation on Apple silicon. Public binary release remains on hold.** The next engineering priorities are the Windows CI failure, saving desktop reports and connecting the advisory cache to real scans.

## What the numbers mean

- **56 of 56** [planned steps](../context/plan.json) have closed work records. No numbered step is active. Each record can include limitations.
- **12 of 12** original [audit defects](../PROJECT_AUDIT.md) have recorded fixes. All five follow-up groups have implementation evidence. This count covers that audit only.
- **209 tests passed locally** in the [build 6 run](../context/progress/56.json), comprising 139 Rust and 70 JS/TS tests. One opt-in public GitHub smoke was skipped. Strict Clippy, contracts, type checks, ESLint and the production build passed.
- **2 of 3** [hosted smoke jobs](https://github.com/phil-on1407/dependency-radar/actions/runs/50560977618) passed on this commit. Ubuntu and macOS passed. Windows failed during JS/TS tests, before the full Rust suite and release benchmark.

### Coverage by interface

The [feature matrix](PARITY.md) classifies each step within the documented scope of each interface. A row can include several different capabilities. For example, CLI scanning works with supplied data while live OSV refresh is a desktop feature.

| Interface | Working in stated scope | Partial | Unverified | Outside scope or unsupported |
|---|---:|---:|---:|---:|
| Desktop | 27 | 22 | 0 | 7 |
| CLI | 35 | 10 | 0 | 11 |
| VS Code | 6 | 24 | 0 | 26 |
| Cursor | 0 | 0 | 56 | 0 |

**38 distinct steps** have at least one partial rating across desktop, CLI and VS Code. The ratings overlap. Cursor has no host verification, so its 56 entries represent one untested host. These counts cannot establish a completion percentage or certify an operating system.

## Open engineering work

The priority order below reflects impact on builds, data reliability and day-to-day use. Each row includes a way to verify completion.

| Priority and area | Current evidence | Completion check |
|---|---|---|
| 1. Windows CI · 37–39 | The [failed job](https://github.com/phil-on1407/dependency-radar/actions/runs/50560977618/job/156011236960) built the CLI, then the editor handshake test could not find it. The [bridge test](../apps/vscode/src/cli-bridge.test.ts#L14) and [extension test](../apps/vscode/src/extension.test.ts#L19) both look for an extensionless file. The [runtime resolver](../apps/vscode/src/cli-bridge.ts#L87) already handles Windows. | Resolve the platform filename in both helpers. Run the real handshake and full Windows job through the final CLI smoke. This failure alone does not establish a Windows desktop failure. |
| 2. Desktop report saving · 25 | [Prepare export](../apps/desktop/src/views/ReportsView.tsx) produces a preview notice. The UI never calls the [Rust export commands](../apps/desktop/src-tauri/src/lib.rs#L771). The relative-path switch changes the omissions notice only. CLI file export works. | Use the same redacted report for preview and save. Verify opt-in paths, destination outside the scanned root, cancellation, overwrite, denied writes and both JSON and Markdown. |
| 3. Advisory cache · 13–15 | [Cache expiration and refresh](../crates/advisory/src/cache.rs) have unit tests. The [live scan path](../crates/engine/src/live.rs) queries OSV directly. No production caller of `resolve_with_cache` was found. Saved scans and the imported offline index are separate features. | Test real scan orchestration with a controlled transport. Count requests for repeated hits and misses. Check force refresh, expired entries, revocation and failure without turning stale data into a clean result. |
| 4. Review decisions and comparison · 23–25 | SQLite save, history, expiry, renewal and revocation work. The [Findings filters](../packages/ui/src/findings/FindingsTable.tsx), [Compare view](../apps/desktop/src/views/HistoryCompare.tsx) and report calls do not carry the full decision policy through to the user. Compare uses saved snapshots. | Show scoped and expired decisions in filters, before/after paths and opt-in reports. Verify accepted risk never closes a technical finding. Check replacement-lockfile comparison against [step 23](../prompts/23-compare.md). |
| 5. Advisory and editor scope · 16–17, 37–39 | Desktop accepts local, session-scoped KEV and EPSS files. [CLI scans](../crates/cli/src/main.rs#L389) use supplied lookup data or an index. [VS Code](../apps/vscode/src/extension.ts#L70) scans local inventory and compares its two latest inventories. | If pursuing the original scope, complete approved feed refresh, live CLI lookup and editor advisory consent and optional assistance. Test offline and revoked states independently. Keep these limits visible until then. |
| 6. Monitoring · 26–27 | The [open-project monitor](../apps/desktop/src/views/ProjectMonitor.tsx) polls known files, supports opt-in daily checks and shows in-app notices. Changed online inputs pause for review. Native notifications are disabled. | Verify native notification opt-in, privacy, mute, deduplication and fallback on each supported host. Preserve manual review of new public keys. |

## What still needs verification

- **Desktop workflows.** Build 6 retained Findings, Graph and Tree while switching saved projects, including a GitHub snapshot. Two real previews matched the stored evidence. Test actual clipboard transfer, opening NVD and OSV links in the system browser, the live Dock icon, narrow and light layouts, 125–200% scaling and screen readers. Clipboard success and denial used mocks.
- **Fix verification.** The [package planner](../crates/core/src/planner/package.rs) checks recorded ranges. The project prompt separates blocked targets, affected parents and unverified candidates. The earlier replay identified 34 distinct candidate versions. They were never submitted for a live recheck. Validate a representative approved target and a before/after rescan in a disposable project. A generated prompt cannot guarantee a conflict-free lockfile.
- **Optional AI.** [Eight profiles and seven actions](AI.md) have offline evidence. Hosted generation, live local inference and actual OS vault operations remain unverified. The earlier DeepSeek connection attempt did not confirm success. Prompt generation needs no provider. Keep credentialed and potentially billed tests separate from routine checks.
- **Quality.** The worst recorded 5,000-node release p95 was 511.20 ms against a 3,000 ms target on the reference Mac. The 85% core line-coverage target remains unmeasured. Peak memory, scrolling and cancellation under load, independent privacy review and a real pilot remain open. See [quality](QUALITY.md) and the [release matrix](RELEASE-MATRIX.md).
- **Distribution.** Rebuild matching desktop, CLI and VSIX packages from the same revision. Verify clean installation, upgrade, rollback and removal on Apple silicon, Intel macOS, Windows and Ubuntu. Exercise Cursor separately. Complete signing, notarization where applicable, public name and identifier review, full Apache-2.0 license text and redistribution review. The owner selected Apache-2.0 for the source repository. The current [license file](../LICENSE) still contains a provisional notice.

## Boundaries to preserve

The desktop uses real projects with explicit OSV or offline index selection. Sample scenarios belong to isolated tests and CLI diagnostics. The scanner does not run scanned projects or modify their dependencies. The [supported format profiles](SUPPORT.md) explain why Go may need a build list, JVM projects may need a saved graph and an unverified registry or missing path must stay unknown. The offline index has one active ecosystem. Treat these as evidence limits when interpreting results.

## Review evidence

This documentation pass rechecked the workflow ledger, all 56 parity rows, the original audit checklist, source call sites and the hosted job logs. Local checks passed for 25 desktop tests covering projects, workflows, reports and decisions, two cache tests, CLI JSON and Markdown exports using the protocol fixture, workflow recovery and the build 6 ZIP checksum. These focused checks overlap the full suite above. No provider, vault or new advisory lookup was used.
