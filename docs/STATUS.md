# Dependency Radar status

## 1.2.2 · 2027-01-02

Scan [Python pylock 1.0](SUPPORT.md#python-pylock-10) across the shared engine. Named locks stay separate. An inventory can contain several environment variants. Missing lists and ambiguous references remain incomplete. See the [release notes](releases/v1.2.2.md) and [checks](../context/progress/64.json).

## 1.2.1 · 2027-01-01

Compare a [CycloneDX build inventory](SUPPORT.md#build-evidence) from version 1.6 or 1.7 locally. Reports and the CLI share the comparison. See the [release notes](releases/v1.2.1.md) and [checks](../context/progress/63.json).

## 1.2.0 · 2026-12-31

The macOS desktop has an opt-in **Network** tab independent of project selection. The [illustrated guide](../README.md#network-preview-on-macos) describes observed counters and coverage gaps. See the [v1.2 downloads](releases/v1.2.md#downloads) and [release checks](../context/progress/62.json). Windows and Linux monitoring, domain enrichment, payload inspection and blocking are outside this preview.

## Source review · 2026-12-31

The [v1.1 release notes](releases/v1.1.md) cover the [offline index follow-up](../context/progress/57.json) and P1 changes. Desktop and CLI now select the last import per ecosystem. Scan setup previews which public versions have current data. The packaged v1.0 downloads are unchanged.

### Completed P1 follow-up

1. **Manage one feed at a time.** Settings previews removal by ecosystem and generation. A restart test verifies preservation of unrelated feeds.
2. **Use a reviewed offline index in the editor.** Trusted local folders can use an external, user-selected SQLite index. The tree shows freshness and incomplete coverage.
3. **Recover incomplete scans in Overview.** The coverage panel shows versions, reasons and actions for expired data, missing feeds, pending permission and retryable failures.

See the [P1 verification record](../context/progress/58.json).

## Historical build 9 review

Reviewed 2026-12-20. The local desktop candidate is version 0.1.0 build 9, built from [8b18d01](https://github.com/phil-on1407/dependency-radar/commit/8b18d01167726a36ba99a9353c8387389a8ea6c0).

**Version 1.0.0** has a [dedicated GitHub release](https://github.com/phil-on1407/dependency-radar/releases/tag/v1.0). The following local evaluation describes its build 9 predecessor. The P0, P1 and P2 changes are implemented. The [release matrix](RELEASE-MATRIX.md) records completed checks and external sign-off still needed.

## What the numbers mean

- **56 of 56** original [planned steps](../context/plan.json) have closed work records. Each record can include limitations.
- **12 of 12** original [audit defects](../PROJECT_AUDIT.md) have recorded fixes. All five follow-up groups have implementation evidence. This count covers that audit only.
- **230 tests passed locally** for build 9, comprising 153 Rust and 77 JS/TS tests. Four opt-in tests are excluded from the offline run. The live target and isolated pasteboard checks passed separately. Strict Clippy, schema, type, lint and web build checks passed.
- **All three hosted smoke jobs** passed on the [previous build 8 commit](https://github.com/phil-on1407/dependency-radar/actions/runs/50564189276), including the Windows CLI handshake. See the [current smoke runs](https://github.com/phil-on1407/dependency-radar/actions/workflows/ci-smoke.yml) and [unsigned installer checks](https://github.com/phil-on1407/dependency-radar/actions/workflows/release-packages.yml) for subsequent commits.

### Coverage by interface

The [feature matrix](PARITY.md) classifies each step within the documented scope of each interface. A row can include several different capabilities. For example, CLI scanning includes online OSV checks while the editor retains a narrower comparison view.

| Interface | Working in stated scope | Partial | Unverified | Outside scope or unsupported |
|---|---:|---:|---:|---:|
| Desktop | 33 | 16 | 0 | 7 |
| CLI | 37 | 8 | 0 | 11 |
| VS Code | 6 | 26 | 0 | 24 |
| Cursor | 0 | 0 | 56 | 0 |

**35 distinct steps** have at least one partial rating across desktop, CLI and VS Code. The ratings overlap. Cursor has no host verification, so its 56 entries represent one untested host. These counts cannot establish a completion percentage or certify an operating system.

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

## P2 and release preparation

- **Monitoring** · `6a23f8a`. The open project can opt into native notices, mute both channels and retain local fallback text. Notifications contain only generic changes or counts. The stored event identity suppresses repeats across restarts. Removal clears the project preference and notice records.
- **Quality** · `edb7a56`, `8b18d01`. Measured core library line coverage reached 86.90%. The 5,000-dependency benchmark peaked at 520.77 ms p95. Cancellation at the analysis stage now returns Canceled even without a history database.
- **Packaging** · `7662def`, `4ce36ff`, `63d45c2`, `d59b463`. The full Apache-2.0 text, copyright notice and target-specific notices ship with the packages. Verification checks the CLI and extension binary bytes. Push checks do not upload packages.
- **Evidence checks** · `6d2c8eb`, `03ed4fd`. In a disposable project OSV confirmed a minimist 1.2.5 finding. A one-time 1.2.6 target check left the original scan approval unchanged. Comparison stayed unverified until a new approved scan. A project prompt also round-tripped through an isolated macOS pasteboard.

## Verification limits and follow-up work

1. Verify actual notification delivery, denial and click-through on each supported OS. Exercise the Dock tile, default browser links, system display scaling, screen readers and large-tree scrolling. Isolated keyboard, rendering and transport tests do not establish those outcomes.
2. Verify clean install, upgrade, rollback and uninstall on independent hardware or VMs. Test the extension in Cursor and perform an independent developer pilot.
3. Review the public name and namespace, third-party redistribution rights, advisory source terms and privacy controls independently. Automated notice checks establish text availability only.
4. The v1.0 downloads lack publisher signatures and notarization. Protected signing and marketplace submission remain separate work.
5. Optional hosted AI, live loopback inference and real vault operations remain unverified. The product works without these. No AI account, user credential or real vault entry was used in the release pass.

## Boundaries to preserve

The desktop uses real projects with explicit OSV or offline index selection. Sample scenarios belong to isolated tests and CLI diagnostics. The scanner does not run scanned projects or modify their dependencies. The [supported format profiles](SUPPORT.md) explain why Go may need a build list, JVM projects may need a saved graph and an unverified registry or missing path must stay unknown. Build 9 and the v1.0 downloads use one active ecosystem. Treat these as evidence limits when interpreting results.

## Review evidence

The [release matrix](RELEASE-MATRIX.md) records the archives and host. The [test receipt](../context/progress/56.json) separates the full offline suite from targeted checks. The public catalog and OSV tests used isolated inputs and no provider key or hosted AI request. See the [user guide](../README.md) for the new controls.
