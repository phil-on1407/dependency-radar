# Release Matrix & Verification Status (Step 30)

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
  - CLI `philon-radar export --input ... --output report.json` currently outputs Markdown format (`956 B`, identical to `report.md`); explicit `--format json` flag parity will be addressed in a follow-up CLI refinement.
- **Private beta artifact list**:
  - `dist-local/philon-radar-0.1.0-macos-arm64.tar.gz` (`2,164,840` bytes, SHA-256 `3c31f20846b0f8ac07cde7db39174add38f9d3daa065b05f3a5926e967d8de2c`, gitignored).
- **Rollback procedure**: See [docs/DELIVERY.md](DELIVERY.md#rollback-procedure) — keep prior verified binary/checksum, back up SQLite before downgrading across schema versions, and revoke outbound consent if reverting to strict local-only operation.
