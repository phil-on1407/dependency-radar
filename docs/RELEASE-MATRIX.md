# Release status · 2027-01-02

## v1.2.2 · 1.2.2

[Step 64](../context/progress/64.json) covers Python pylock 1.0 scanning and replacement. See the [release notes](releases/v1.2.2.md). macOS 15.7.7 arm64, Rust 1.100.1, Node 22.24.0 and pnpm 10.8.1. The local builds below are separate from hosted downloads.

| Local package | SHA-256 |
|---|---|
| `philon-radar-1.2.2-darwin-arm64.vsix` | `26b7aedc086164908018979b5330c4ddb9248867a10d97532e0b7e454b38f56c` |
| `philon-radar-1.2.2-macos-arm64.tar.gz` | `270347ab7c03d4ded4a989aa7a87721ca494b175269c4e34c0d94bcb6bc35ede` |
| `philon-radar-desktop-1.2.2-macos-arm64.dmg` | `70b8ffc5b76666d24ece02dce92f875859174e9d47c6778e31e890f24d4cb753` |
| `philon-radar-desktop-1.2.2-macos-arm64.zip` | `381cfd74c10d3b25791a307a79879d08da80ab504292d9022787d41f912857d4` |

The CLI and VSIX passed extraction and smoke checks. The packaged CLI checked both fixture packages against a synthetic offline PyPI index and found the expected advisory. VS Code 1.151.1 installed and removed the VSIX in an isolated profile. The ZIP passed strict ad hoc signature verification and two isolated launches with SQLite integrity checks. The DMG passed image verification. Native editor activation, Cursor, assistive technology, interactive installation on other hosts, Developer ID, notarization and Authenticode remain unverified.

Require passing main smoke and all four packaging targets on one commit before tagging. After publication verify the [manifest](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/SHA256SUMS) against all 16 packages. To roll back, restore a compatible backup and verified [v1.2.1 binaries](releases/v1.2.1.md#downloads). They skip pylock files.

## v1.2.1 · 1.2.1

The [release notes](releases/v1.2.1.md) and [step 63](../context/progress/63.json) cover local CycloneDX 1.7 comparison. The protocol remains 1.0.0. Existing 1.6 export and the macOS-only Network preview are unchanged.

Apple silicon, macOS 15.7.7. The extracted ZIP passed strict ad hoc signature verification and two launches using an isolated profile with SQLite integrity checks. The DMG passed integrity verification. The CLI and VSIX passed extraction and smoke tests. These hashes apply only to local builds.

| Local package | SHA-256 |
|---|---|
| `philon-radar-1.2.1-darwin-arm64.vsix` | `5a27e402209c4c885bf4402002f0b66cc9ff484b7c1af2b34e745fdaf65e0e24` |
| `philon-radar-1.2.1-macos-arm64.tar.gz` | `3f444aecdb9397117f27a609ffe1a04e98ea2891c8335adfb25dd79da2d697ee` |
| `philon-radar-desktop-1.2.1-macos-arm64.dmg` | `f423f849963014a4a86fbe8920423dc5c2015617ac6edd9a1ebd6ff6b5d48851` |
| `philon-radar-desktop-1.2.1-macos-arm64.zip` | `975388a26b939587db024787a601d8aa3425f7ebfd4c08fddb78fd461f78bc1e` |

Require successful main smoke and all four packaging jobs on one commit before tagging. Verify all 16 public packages against the [published manifest](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.1/SHA256SUMS) after the workflow publishes. Native interactive checks on other hosts, screen readers, Apple notarization, Developer ID and Windows Authenticode remain outstanding. To roll back, use verified [v1.2 packages](releases/v1.2.md#downloads) with a compatible history backup. That reader accepts only 1.6 build documents.

## v1.2 · 1.2.0

The [v1.2 release](releases/v1.2.md) aligns the desktop, CLI and VSIX at 1.2.0 and keeps protocol 1.0.0. Network is a macOS desktop preview. The [release record](../context/progress/62.json) covers the remaining four opt-in checks. The tag workflow requires matching main CI, 16 packages and verification of each remote digest before publication. Use the [public checksum manifest](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2/SHA256SUMS) for downloads.

### Local candidate checks

The builds in `dist-local/Network-1.2.0/` include an unpacked Apple silicon app and eight archives with a separate `SHA256SUMS` manifest. The staging directory was isolated from v1.1. Both architectures passed strict ad hoc signature checks, two launches from the extracted ZIP with disposable history, CLI fixture scans, VSIX binary parity, license inventory and DMG integrity checks. Intel ran under Rosetta on Apple silicon. No physical Intel host was used.

| Desktop artifact | Local SHA-256 |
|---|---|
| Apple silicon DMG | `06821502098e2f99857fbc5ea8f49f2b25dcddb37277b576380b63b12ef44a53` |
| Apple silicon ZIP | `eb9388b39eb021914f6a2031a43d0550f5cbff604cc9c58ad6d6ab6fc82f4e72` |
| Intel DMG | `896628b01a91252f9c0b1a23935f6fb54c13a818a65a45e13412ea211a14493a` |
| Intel ZIP | `e945ab798a59b07951b6f7108fc785d897163956a4c670a3ef8d06b737502641` |

See [step 61](../context/progress/61.json) for the exact scope. Developer ID signing, notarization, native Intel validation, other macOS builds and a full-device resource measurement are pending. Keep the earlier installation until validation is complete. There is no network database migration to roll back.

## v1.1 · 1.1.0

The [v1.1 notes](releases/v1.1.md) cover [mixed offline feeds](../context/progress/57.json) and [three P1 workflows](../context/progress/58.json). The [release receipt](../context/progress/59.json) records 159 regular Rust tests, four separately enabled tests and 84 JS/TS tests. Core line coverage reached 86.90%. The worst combined release p95 for 5,000 dependencies on this Apple silicon host was 501.50 ms. See the [UI review](design/REVIEW-LOG.md).

The local arm64 candidate passed ZIP extraction, strict ad hoc signature validation, two isolated launches with a saved snapshot, DMG verification, CLI and VSIX checks and installation and removal in a disposable VS Code 1.151.1 profile. These local checksums identify only the self-builds in `dist-local/aarch64-apple-darwin/`. Use the [published checksum manifest](https://github.com/phil-on1407/dependency-radar/releases/download/v1.1/SHA256SUMS) for hosted builds.

| Local artifact | SHA-256 |
|---|---|
| Desktop ZIP | `f4e80d776549356a73b3c619106251a94cc40a31dec16c7d1029c33a667f5f4a` |
| Desktop DMG | `98c205d6dd7793bfb49da4ef14682ed8bee0bd2f7a01151a5d6ef4f4dfa31b43` |
| CLI archive | `5fd4445abada48188226192b8a563b28fc306c7d3423369a0a1c46d936bb943b` |
| VSIX | `f9cd2c316e9e17e8ba6a585758816effe0739ddc9c796fcb09bd2aaad429fbdc` |

Publication requires the matching main smoke run and all 16 verified packages. The tag job checks the remote digests before publishing. Developer ID, notarization and Authenticode remain unavailable. Native interactive checks on other operating systems, Cursor, screen readers and live AI providers remain outside the verified scope.

## v1.0 · 1.0.0

The [public release](https://github.com/phil-on1407/dependency-radar/releases/tag/v1.0) provides desktop installers, standalone CLI archives and platform-specific VSIX files for both Mac architectures, Windows x64 and Linux x64. Use the [release checksum list](https://github.com/phil-on1407/dependency-radar/releases/download/v1.0/SHA256SUMS) for those downloads. Earlier checksums below apply only to historical builds.

The tag workflow requires successful packaging on four runners and [smoke checks](https://github.com/phil-on1407/dependency-radar/actions/workflows/ci-smoke.yml) on the same main commit. It checks the draft asset names, sizes and SHA-256 digests before publication. The macOS app is ad hoc signed. Developer ID, notarization, Windows publisher signatures, native notification delivery on every OS, independent review and marketplace distribution remain open. See [delivery instructions](DELIVERY.md).

## Build 9 · 2026-12-20

All eight local packages below are in `dist-local/Build-9/`. The CLI is byte-identical to the one inside the corresponding VSIX. Both read-only DMGs passed image verification. Each app was copied from a read-only mount into a temporary installation, checked against the ZIP and removed. The Apple silicon app also passed a file-level rollback to build 8 and back. Both CLIs scanned with fresh databases and reopened history in separate processes. Intel executables were cross-compiled on Apple silicon and the CLI ran through Rosetta. The arm64 VSIX installed and uninstalled in a disposable VS Code profile. Its ten commands, handshake, declined permission and redacted preview were verified separately.

These artifacts are for engineering use. The macOS apps carry ad hoc signatures. No Developer ID, notarization, Windows signing, hardware certification or independent review is implied. The target notice generator found license texts for 306 resolved dependencies on each Mac target, 378 on Linux and 297 on Windows.

| Artifact | SHA-256 |
|---|---|
| `philon-radar-0.1.0-darwin-arm64.vsix` | `d4113380ca63400918097e1b948d8b2877f27160a68c42d2de6b835504fe9a1f` |
| `philon-radar-0.1.0-darwin-x64.vsix` | `f9c0cc0a2e8114cebdec636f8f58caacb50a819d1dfce25227faf8763cb8bf82` |
| `philon-radar-0.1.0-macos-arm64.tar.gz` | `f77989450625b87141e5373b969ac7d805401f1f06f274be7ddfc50b9b2de1cc` |
| `philon-radar-0.1.0-macos-x64.tar.gz` | `c3dc7760c6c31c2f8f90ee3d60efcf22f369cc38b059192c90cbf754008e69d3` |
| `philon-radar-desktop-0.1.0-macos-arm64.dmg` | `063f277a4c86e469d275ee3960b81ba65d66ea6300cc874c98defa528ae1ec05` |
| `philon-radar-desktop-0.1.0-macos-arm64.zip` | `0b76c54636b79cb942e402f2561bfd3f6b51cc8fe44a7d3e454bdba56da7af9a` |
| `philon-radar-desktop-0.1.0-macos-x64.dmg` | `a4a0f5a2abaca3e2db5b612ee2b430d0689df4e253848e614231eef649b9b6ef` |
| `philon-radar-desktop-0.1.0-macos-x64.zip` | `ed6710ade1e60f26b98a395434246a9f3c60b4f3ebffb3892b1e34d2ea3495ba` |

## Build 8 on Apple silicon

The local `dist-local/Build-8/` directory contains all three packages. Verified ZIP extraction, the ad hoc signature, bundle version 8, checksums and identical CLI bytes inside the two CLI distributions. Build 7 was superseded after a synchronous macOS save dialog stopped responding during cancellation. Build 8 uses asynchronous native sheets. Escape and Cancel both returned to Reports. Native checks also exposed the scoped review filter and saved before/after paths. Actual report writes were verified in temporary directories through Rust tests. Other native hosts, editor UI, provider generation, OS vault operation and signing for distribution remain open.

| Artifact | SHA-256 |
|---|---|
| `Dependency-Radar-Build-8.zip` | `af8994878fc7dec1ad88dc85ba78c1867b1b056f44e6faed74e157367a766436` |
| `philon-radar-0.1.0-darwin-arm64.vsix` | `a0102a906b7fd44dd6c11204214e7999de930096ac275da3d0e88afbb5d956e3` |
| `philon-radar-0.1.0-macos-arm64.tar.gz` | `70b2bb36f42ac02063f80d2e442d5c56f8506b38ee605a997578ff585b429907` |

## Earlier local candidate gate · 2026-12-19

**Public release decision — NO-GO.** All artifacts remain local. The candidate uses version 0.1.0, protocol 1.0 and provisional net.philon.radar / philon-radar identifiers. See [feature status](PARITY.md), [build instructions](DELIVERY.md) and [draft notes](../CHANGELOG.md). This entry supersedes the earlier beta gate.

| Surface | Verified on macOS 15.7.7 arm64 | Open gate |
|---|---|---|
| Desktop | Embedded production web assets, verified read-only DMG, local .app ZIP allowlist, extraction, strict ad hoc signature check, native SQLite and parity tests | Developer ID, notarization, full accessibility and clean OS install |
| CLI | Release tarball, isolated binary, A/B/C/D, 13 local fixture inventories, offline OSV, SARIF, SBOM | Intel, Windows, Linux and real hosted provider verification |
| Editor | CLI bytes identical, VSIX inventory and version, VS Code 1.151.1 isolated install/list/uninstall, macOS development host scan | Cursor and other target architectures |
| Shared | 118 offline Rust tests, one separate GitHub network smoke and 56 JS/TS tests, strict Clippy, typecheck, ESLint, schema checks and workflow recovery | Independent privacy review, real pilot and measured line coverage |

Candidate artifacts and SHA-256 values are recorded in the adjacent local checksum files and the [step 56 receipt](../context/progress/56.json). Each rebuild replaces local checksums. The scanner has no automatic updater. Rollback requires a verified previous binary and compatible database backup.

### Post-gate UI v2 refresh

Same local version, new desktop and extension bytes. Dark default with light/system alternatives, source-linked graph and session controls. The three-ring icon replaces the beta artwork. Review fixes is contextual within the inspector and Findings. The navigation rail has no subscription or upgrade item. The subsequent project-only desktop build shows live progress, distinguishes stored history from a new scan and requires explicit OSV review. Native results matched the local CLI inventory and hashes on the same real repository. The CLI archive includes the English README and cover image.

| Project-only candidate | SHA-256 |
|---|---|
| `philon-radar-0.1.0-darwin-arm64.vsix` | `fe85ce5e45cd3e60688a20b41a7896ea7e10b16c3a2a5f15f521f64fd7f0ee74` |
| `philon-radar-0.1.0-macos-arm64.tar.gz` | `06502a67bee0722831ce418d03e983cb1efaff0fc8577f10e23e7bedf664b4d7` |
| `philon-radar-desktop-0.1.0-macos-arm64.dmg` | `910e5d045181b86cf4e1a675510cf15a94007f7d138a198f10febe4bf568ceb4` |
| `philon-radar-desktop-0.1.0-macos-arm64.zip` | `24561c1046c3ff4ea4cc1789dd753fa4c3708a285414035cef779727bed16948` |

The [post-plan audit](../PROJECT_AUDIT.md) covers the corrections in this build and the native saved-snapshot verification. These hashes supersede the earlier candidates. Developer ID and public distribution gates remain open.

### Project tree and macOS refresh

The local bundle build number is 2. AppKit loads the embedded three-ring ICNS when the application starts. The native app exposed Project, Local folder, Browse and GitHub URL. The Dock itself did not respond to accessibility inspection. Visual confirmation of the live Dock tile remains open. The default-branch reader passed a network smoke test on a public npm repository using temporary in-memory storage with no advisory or AI requests. See [GitHub tree API](https://docs.github.com/en/rest/git/trees) and [GitHub blob API](https://docs.github.com/en/rest/git/blobs).

### Owner actions before distribution

- [ ] Confirm unique public branding, ownership, full license text and third-party redistribution rights. Generated notices inventory 293 resolved dependencies including build tools. All 17 earlier gaps have texts. Verify rights for SDK-derived bindings before distribution.
- [ ] Verify Intel macOS, Windows, Linux and Cursor in isolated environments. Confirm install, rollback and upgrade paths and screen-reader operation.
- [ ] Review consent, authenticated data sources, opt-in AI and vault behavior and supported comparator limits. No paid provider calls or external submissions were tested.
- [ ] Review pinned workflow revisions and hosted signing procedures. Obtain signing credentials outside repository and pull-request contexts. No releases, tags, uploads or submissions were made.

## Historical beta record

### Release Matrix & Verification Status (Step 30)

This matrix tracks **actual observed verification** on real hosts. Targets that have not been built or executed on native hardware are marked **Pending**.

## Build & Package Matrix

| Target | Artifact Format | Workflow Job | Status | Checksum / Evidence | Signing / Notarization |
| --- | --- | --- | --- | --- | --- |
| **macOS 15.7.7 arm64** (Apple M3 Pro) | CLI `.tar.gz` | `cli-archives` + `tools/package-cli.mjs` | **Verified (local)** | `dist-local/philon-radar-0.1.0-macos-arm64.tar.gz` (2,164,840 bytes), SHA-256 `3c31f20846b0f8ac07cde7db39174add38f9d3daa065b05f3a5926e967d8de2c`; clean-profile `version --json` (`0.1.0`, `Phil On`) and `demo scan --case B --format json` (`schemaVersion: 1.0.0`) PASS | Unsigned (Pending Developer ID) |
| **macOS arm64** | Desktop `.dmg` | `desktop-installers` | **Pending** | Workflow defined; `tauri` CLI not installed on local runner | Pending Developer ID + notarization |
| **macOS x64 (Intel)** | CLI `.tar.gz` / Desktop `.dmg` | `cli-archives` / `desktop-installers` | **Pending** | Workflow defined; requires Intel runner or cross-target toolchain | Pending Developer ID + notarization |
| **Windows x64** | CLI `.zip` / Desktop `.exe` (NSIS) & `.msi` | `cli-archives` / `desktop-installers` | **Pending** | Workflow defined; requires Windows runner + WebView2 runtime check | Pending Authenticode signing |
| **Ubuntu 24.04 x64** | CLI `.tar.gz` / Desktop `.deb` & `.AppImage` | `cli-archives` / `desktop-installers` | **Pending** | Workflow defined; requires Linux runner + WebKitGTK 4.1 libraries | Unsigned (SHA-256 planned) |
| **macOS 15.7.7 arm64** | VS Code / Cursor `.vsix` | `vsix-packages` + `tools/package-vsix.mjs` | **Verified (archive + smoke)** | `dist-local/philon-radar-0.1.0-darwin-arm64.vsix` (2,173,622 bytes), SHA-256 `53e036e2b04816d07b47dc36a8e8ee7808ea88586acfdca6882f9fa6321b32ed`; 16 entries verified (no tests/secrets/context); extracted CLI smoke PASS (`0.1.0`, `1.0.0`, `Phil On`). Live VS Code & Cursor GUI activation **Pending**. | Unsigned (no Marketplace submission) |
| **macOS x64 / Linux x64 / Windows x64** | VS Code / Cursor `.vsix` | `vsix-packages` | **Pending** | Workflow defined; requires platform runners | Unsigned (no Marketplace submission) |

## Verification Gate Summary

- **Package hygiene**: `tools/package-cli.mjs` verified archive entries strictly equal `LICENSE`, `README.md`, and `philon-radar` (zero `context/`, `.local-review/`, `prompts/`, `.env`, keys, or SQLite DBs).
- **Displayed version & attribution**: Verified via `philon-radar version --json` (`0.1.0`, `Phil On`) and desktop `CreditsView.tsx` / `SettingsCredits.test.tsx` (`Phil On`, `https://philon.net`, `https://ko-fi.com/philon1988`).
- **Missing credentials / external blockers**:
  - Apple Developer ID certificate and notarization credentials: **Not configured**.
  - Windows Authenticode signing certificate: **Not configured**.
  - Hosted CI runners for Intel macOS, Windows x64, and Ubuntu x64: **Not yet dispatched**.
- **Public release publication**: **DISABLED** (`workflow_dispatch` only; zero tags, releases, or uploads).

## Beta Gate Decision (Step 31)

- **Decision**: **APPROVE FOR PRIVATE BETA (Local / Source Evaluation) — HOLD PUBLIC RELEASE**.
- **Rationale**:
  - Offline zero-account core engine, npm v2/v3 parser, local drift checks, SQLite atomic snapshots, consent allowlist, OSV/KEV/EPSS lookup, Compare (including `Unverified` timeout handling, `Withdrawn`, `ScopeChanged`), Upgrade Planner, Review Decisions, default-redacted Export, Settings & Credits, and macOS arm64 CLI release archive are all implemented and verified locally.
  - **Public release blockers**:
    1. Native desktop installers (`.dmg`, `.msi`, `.exe`, `.deb`, `.AppImage`) and cross-OS CLI binaries (Intel macOS, Windows x64, Ubuntu x64) are **Pending** CI execution.
    2. Code signing and notarization certificates (Apple Developer ID, Windows Authenticode) are **Not configured**.
    3. Manual assistive-technology walkthroughs (VoiceOver/NVDA/Orca), 125–200% OS display scaling checks, and real pilot user testing remain **Pending**.
    4. Final trademark and legal clearance for **Dependency Radar** / `philon-radar` is **Pending**.
    5. Automated Rust line-coverage tooling (`cargo-llvm-cov`/`grcov`) is **Not installed** on this host.
- **Known issues**:
  - Transient empty-state flash on `dependencies` `mode=tree` while async sample snapshot loads in standalone Vite dev mode (logged in `docs/design/REVIEW-LOG.md`).
  - `deep` / `cyclic` 5,000-node npm v3 parse time is ~460–510 ms in release mode (well under 3,000 ms target, optimization candidate for >20k nodes).
  - CLI export defaults to Markdown even for a JSON filename. Follow-up verification on 2026-12-20 confirmed both `--format json` and `--report-format json` produce valid JSON.
- **Private beta artifact list**:
  - `dist-local/philon-radar-0.1.0-macos-arm64.tar.gz` (`2,164,840` bytes, SHA-256 `3c31f20846b0f8ac07cde7db39174add38f9d3daa065b05f3a5926e967d8de2c`, gitignored).
- **Rollback procedure**: See [docs/DELIVERY.md](DELIVERY.md#rollback-procedure) — keep prior verified binary/checksum, back up SQLite before downgrading across schema versions, and revoke outbound consent if reverting to strict local-only operation.

## Post-audit release performance

2026-12-19 · macOS arm64 · Rust 1.100.1 · 10 samples per topology. Ran `cargo test --offline --locked --release -p philon-radar-parsers --test perf_hardening -- --nocapture`. Both tests passed. The times below combine parsing, tree construction and the focused graph. They exclude network time and native rendering.

| Generated topology | Occurrences | Edges | Median | p95 | Target |
|---|---:|---:|---:|---:|---:|
| Wide | 5,001 | 5,000 | 19.76 ms | 20.38 ms | < 3 s |
| Deep | 5,002 | 5,025 | 445.72 ms | 448.13 ms | < 3 s |
| Cyclic | 5,002 | 7,001 | 502.05 ms | 511.20 ms | < 3 s |

## Desktop build 3 · staged update

The Project fixes and explicit Add → mode selection → Scan workflow are in `dist-local/Project-update/Dependency Radar.app`. The earlier build 2 artifacts above remain unchanged so the active desktop session can retain its in-memory key. The staged ZIP SHA-256 is `fe735d6dd08093d97ac9f61aafe1a645724e74e4176ea42a057f04a1d42dd841`. The extracted signature and embedded preparation and scan commands were verified. The release build was not launched over the existing session. This pass ran 123 Rust and 61 JS/TS tests. The opt-in live GitHub smoke was excluded. No new online advisory or AI request was made. See the step 56 receipt for details.

## Desktop build 4 · package review

2026-12-20. Staged separately at `dist-local/Upgrade-review/Dependency Radar.app`. Archive `Dependency-Radar-Upgrade-review.zip` has SHA-256 `043b3be5436dde8dabcd4ff895e8a36744ec853a58e6215cc070e61cabbd788a`. Strict ad hoc signature verification passed after extraction. Native macOS review used an existing snapshot, confirmed one package with multiple CVEs and a blocked range and another with two independent release lines. No online target query, credential operation, model request or publication was performed.

The offline workspace run passed 134 Rust tests with the opt-in GitHub smoke skipped. All 65 JS/TS tests, strict Clippy, protocol checks, type checking, ESLint and web and desktop builds passed. Test coverage includes approved exact targets, incomplete responses, repeated advisories, parent conflicts, stale checks, cancellation and grounded AI previews. Earlier release gates remain in effect.

## Desktop build 5 · Dependencies

2026-12-20. Local macOS arm64 app in `dist-local/Dependencies/Dependency Radar.app`. The archive `Dependency-Radar-Dependencies.zip` has SHA-256 `752010f0fe47222726da2488ec07dbf14a89f121a23ef5580c665e421d7ab12f`. Verified the extracted ad hoc signature, the embedded commands and both saved-project sources on a native dark 1280 × 800 window. Graph and Tree exposed the same two NVD destinations and the selected release's patch prompt. The prompt preview contained CVSS scores, a candidate marked unverified and an incompatible parent range. Clipboard tests simulated both success and failure. Native clipboard replacement, browser launch, other OS targets and wider accessibility validation remain unverified. The offline suite passed 136 Rust tests and 69 JS/TS tests. Earlier release gates remain open.

## Desktop build 6 · Toolbar and project prompts

2026-12-20. The macOS arm64 ZIP in `dist-local/Project-prompt/` has SHA-256 `5beddfe9eacb8d9a03a0ca6a32449db3c1c1f32939526432a49191edd3326f27`. Verified extraction, bundle version 6 and the ad hoc signature. In a dark macOS window (2926 × 1888 capture), clicking the toolbar and using the arrow keys and Return switched saved projects in Findings, Graph and Tree, including a GitHub snapshot. The native previews matched the independent offline snapshot checks for two projects. The prompt distinguished blocked ranges, affected parents and candidates requiring verification. No live clipboard write, provider call or advisory refresh was performed. Clipboard success and denial used mocks. Other hosts, light and narrow layouts, screen readers, notarization and earlier release gates remain unverified for this build.
