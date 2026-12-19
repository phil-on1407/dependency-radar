# Dependency Radar for VS Code & Cursor

Free, local-first, read-only dependency risk scanner for **VS Code** (`>= 1.90.0`) and **Cursor**. Shares the exact same Rust engine and `ProtocolEnvelope v1` schema as Dependency Radar Desktop and CLI.

No desktop installation, account, subscription, runtime download, or AI key is required.

## Manual VSIX Installation

```bash
# VS Code
code --install-extension philon-radar-0.1.0-<platform>-<arch>.vsix

# Cursor
cursor --install-extension philon-radar-0.1.0-<platform>-<arch>.vsix
```

- **Upgrade**: Install the newer matching platform `.vsix` over the existing version.
- **Uninstall**: `code --uninstall-extension philon.philon-radar` (or remove via Extensions sidebar).

## Local-Only & Security Posture

- Bundles the platform-specific `philon-radar` binary strictly under `bin/<platform>-<arch>/`. **Never** searches `PATH` or executes binaries inside your workspace.
- Scanning real project folders requires **Workspace Trust**. Untrusted workspaces cannot start project scans.
- Remote SSH/WSL/Container host bundles are currently excluded from beta support; install on local desktop hosts.
- If you install a mismatched platform/architecture `.vsix`, the extension shows a clear recovery message directing you to install the matching `.vsix` or self-build from source.

## Commands

- **Dependency Radar: Scan Workspace**
- **Dependency Radar: Why Installed?**
- **Dependency Radar: Open Finding**
- **Dependency Radar: Compare Scans** compares file hashes and package occurrences from the last two local scans of the same trusted folder. Switching roots or clearing diagnostics discards that in-memory pair. Use desktop history to verify advisory outcomes.
- **Dependency Radar: Cancel Scan**
- **Dependency Radar: Clear Diagnostics**
- **Dependency Radar: Open Credits**

## Attribution & Support

Created by **Phil On** — [https://philon.net](https://philon.net)

Support development voluntarily: [Support on Ko-fi](https://ko-fi.com/philon1988) (`https://ko-fi.com/philon1988`)

Proposed `Apache-2.0` (provisional pending final trademark clearance).
