# Dependency Radar status

Reviewed 2026-12-20 against [build 8 at dfe2bdb](https://github.com/phil-on1407/dependency-radar/commit/dfe2bdbc72ce10e88c5db86d7e1b2c7643869183), desktop 0.1.0 build 8.

**Ready for local evaluation on Apple silicon. Public binary release remains on hold.** The three P0 and five P1 changes are implemented. Check the [latest hosted run](https://github.com/phil-on1407/dependency-radar/actions/workflows/ci-smoke.yml) for the Windows runner result after the test path fix.

## What the numbers mean

- **56 of 56** [planned steps](../context/plan.json) have closed work records. No numbered step is active. Each record can include limitations.
- **12 of 12** original [audit defects](../PROJECT_AUDIT.md) have recorded fixes. All five follow-up groups have implementation evidence. This count covers that audit only.
- **221 tests passed locally** in the [build 7 run](../context/progress/56.json), comprising 146 Rust and 75 JS/TS tests. Two opt-in network checks were excluded. The catalog test passed separately. Build 8 retested the native dialog fix and report pipeline. Strict Clippy, contracts, type checks, ESLint and the production build passed.
- **2 of 3** [hosted smoke jobs](https://github.com/phil-on1407/dependency-radar/actions/runs/50560977618) passed on the earlier build 6 commit. Ubuntu and macOS passed. Windows failed during JS/TS tests, before the full Rust suite and release benchmark.

### Coverage by interface

The [feature matrix](PARITY.md) classifies each step within the documented scope of each interface. A row can include several different capabilities. For example, CLI scanning includes online OSV checks while the editor retains a narrower comparison view.

| Interface | Working in stated scope | Partial | Unverified | Outside scope or unsupported |
|---|---:|---:|---:|---:|
| Desktop | 32 | 17 | 0 | 7 |
| CLI | 37 | 8 | 0 | 11 |
| VS Code | 6 | 26 | 0 | 24 |
| Cursor | 0 | 0 | 56 | 0 |

**36 distinct steps** have at least one partial rating across desktop, CLI and VS Code. The ratings overlap. Cursor has no host verification, so its 56 entries represent one untested host. These counts cannot establish a completion percentage or certify an operating system.

## P0 and P1 implementation

| Priority | Change | Evidence and remaining boundary |
|---|---|---|
| P0 | Windows CI · `bbf822d` | Both test helpers now resolve the native executable name including the Windows suffix. The handshake test prefers the current CI debug build. |
| P0 | Desktop export · `1e970cf`, `dfe2bdb` | A single Rust renderer drives preview and atomic save. Tested path opt-in, redaction, cancellation, denied writes, collisions and target exclusion. On macOS build 8, Escape and Cancel returned to Reports. |
| P0 | OSV cache · `a8d9406` | Approved scans reuse complete hits and misses for 24 hours. Explicit rescans bypass the cache. Tests cover detail revisions, previous hits, incomplete refresh, expiration and revocation. |
| P1 | Decisions · `302acbd` | Filter active, expired and revoked decisions. Match workspace and version together. Compare shows current policy and Reports can include scoped decisions without notes. |
| P1 | Compare · `99c29e9` | Saved snapshots show before and after paths. Reports accept a comparison baseline. A separate local replacement diff compares inventory without changing files or certifying a CVE fix. |
| P1 | KEV and EPSS · `64f26fb` | Session downloads require individual approval. Public smoke checks read 1,861 CISA records and 430,779 daily FIRST scores. Local imports remain available. |
| P1 | CLI online · `d656baa` | An external one-time policy selects exact public keys. A temporary public lodash 4.17.20 case returned four advisories including CVE-2021-23337. The next scan reused the cache. |
| P1 | Editor · `d6b9c9f`, `98fcc23` | Trusted online scan selection and optional risk explanation with separate SecretStorage, reviewed payload and cancellation. Tested the CLI bridge and mocked editor approval. Live AI, native storage and Cursor are unverified. |

**Remaining P2 work.** Monitoring covers the open project with in-app notices. Native notifications, mute behavior across hosts and fallback verification remain open.

## What still needs verification

- **Desktop workflows.** Build 6 retained Findings, Graph and Tree while switching saved projects, including a GitHub snapshot. Two real previews matched the stored evidence. Test actual clipboard transfer, opening NVD and OSV links in the system browser, the live Dock icon, narrow and light layouts, 125–200% scaling and screen readers. Clipboard success and denial used mocks.
- **Fix verification.** The [package planner](../crates/core/src/planner/package.rs) checks recorded ranges. The project prompt separates blocked targets, affected parents and unverified candidates. The earlier replay identified 34 distinct candidate versions. They were never submitted for a live recheck. Validate a representative approved target and a before/after rescan in a disposable project. A generated prompt cannot guarantee a conflict-free lockfile.
- **Optional AI.** [Eight profiles and seven actions](AI.md) have offline evidence. Hosted generation, live local inference and actual OS vault operations remain unverified. The earlier DeepSeek connection attempt did not confirm success. Prompt generation needs no provider. Keep credentialed and potentially billed tests separate from routine checks.
- **Quality.** The worst recorded 5,000-node release p95 was 511.20 ms against a 3,000 ms target on the reference Mac. The 85% core line-coverage target remains unmeasured. Peak memory, scrolling and cancellation under load, independent privacy review and a real pilot remain open. See [quality](QUALITY.md) and the [release matrix](RELEASE-MATRIX.md).
- **Distribution.** Build 8 contains matching local desktop, CLI and VSIX artifacts. Verify clean installation, upgrade, rollback and removal on Apple silicon, Intel macOS, Windows and Ubuntu. Exercise Cursor separately. Complete signing, notarization where applicable, public name and identifier review, full Apache-2.0 license text and redistribution review. The owner selected Apache-2.0 for the source repository. The current [license file](../LICENSE) still contains a provisional notice.

## Boundaries to preserve

The desktop uses real projects with explicit OSV or offline index selection. Sample scenarios belong to isolated tests and CLI diagnostics. The scanner does not run scanned projects or modify their dependencies. The [supported format profiles](SUPPORT.md) explain why Go may need a build list, JVM projects may need a saved graph and an unverified registry or missing path must stay unknown. The offline index has one active ecosystem. Treat these as evidence limits when interpreting results.

## Review evidence

The [release matrix](RELEASE-MATRIX.md) records the archives and host. The [test receipt](../context/progress/56.json) separates the full offline suite from targeted checks. The public catalog and OSV tests used no user project, provider key or hosted AI request. See the [user guide](../README.md) for the new controls.
