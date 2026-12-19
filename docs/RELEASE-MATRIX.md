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

## Verification Gate Summary

- **Package hygiene**: `tools/package-cli.mjs` verified archive entries strictly equal `LICENSE`, `README.md`, and `philon-radar` (zero `context/`, `.local-review/`, `prompts/`, `.env`, keys, or SQLite DBs).
- **Displayed version & attribution**: Verified via `philon-radar version --json` (`0.1.0`, `Phil On`) and desktop `CreditsView.tsx` / `SettingsCredits.test.tsx` (`Phil On`, `https://philon.net`, `https://ko-fi.com/philon1988`).
- **Missing credentials / external blockers**:
  - Apple Developer ID certificate and notarization credentials: **Not configured**.
  - Windows Authenticode signing certificate: **Not configured**.
  - Hosted CI runners for Intel macOS, Windows x64, and Ubuntu x64: **Not yet dispatched**.
- **Public release publication**: **DISABLED** (`workflow_dispatch` only; zero tags, releases, or uploads).
