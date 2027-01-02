# Dependency Radar for VS Code & Cursor

Free, local-first, read-only dependency risk scanner for **VS Code** (`>= 1.90.0`) and **Cursor**. Shares the exact same Rust engine and `ProtocolEnvelope v1` schema as Dependency Radar Desktop and CLI.

No desktop installation, account, subscription, runtime download, or AI key is required.

Python `pylock.toml` and named locks such as `pylock.ci.toml` appear separately in the dependency tree. Review incomplete coverage when a reference matches multiple environments or a dependency list is missing.

## Manual VSIX Installation

```bash
# VS Code
code --install-extension philon-radar-1.2.2-<platform>-<arch>.vsix

# Cursor
cursor --install-extension philon-radar-1.2.2-<platform>-<arch>.vsix
```

- **Upgrade**: Install the newer matching platform `.vsix` over the existing version.
- **Uninstall**: `code --uninstall-extension philon.philon-radar` (or remove via Extensions sidebar).

## Local defaults and optional requests

- Bundles the platform-specific `philon-radar` binary strictly under `bin/<platform>-<arch>/`. **Never** searches `PATH` or executes binaries inside your workspace.
- Scanning real project folders requires **Workspace Trust**. Untrusted workspaces cannot start project scans.
- Remote SSH/WSL/Container host bundles are currently excluded from beta support; install on local desktop hosts.
- If you install a mismatched platform/architecture `.vsix`, the extension shows a clear recovery message directing you to install the matching `.vsix` or self-build from source.

## Commands

- **Dependency Radar: Scan Workspace** reads the inventory locally.
- **Dependency Radar: Scan with Offline OSV Index** opens a local file picker after the workspace trust check. Select the SQLite database previously created by the CLI with `index import --db INDEX`, outside all workspace folders. Choose the database again for each scan. The extension never saves this path in workspace settings. Check **Findings & Coverage** for the checked count and each ecosystem's freshness. A missing or expired feed leaves partial coverage without an online fallback.
- **Dependency Radar: Review and Scan with OSV** shows exact public versions from the bundled CLI. Select the entries and confirm **Check once**. Only the selected public versions and returned advisory IDs go to OSV. A missing or declined approval makes no request.
- **Dependency Radar: Manage Editor AI Key** lets you save, replace or delete an editor-only key in SecretStorage. Desktop settings and keys remain separate.
- **Dependency Radar: Explain Finding with AI** requires a confirmed public finding from the current online scan. Choose a finding, version, provider and model. Check the destination, model, cost notice and exact redacted evidence before **Send once**. The editor uses fixed OpenAI, Anthropic, DeepSeek, OpenRouter, Gemini, Ollama or LM Studio profiles. Local profiles take no cloud key. Cancel stops the local process. It cannot recall a transmitted request.
- **Dependency Radar: Why Installed?**
- **Dependency Radar: Open Finding**
- **Dependency Radar: Compare Scans** compares file hashes and package occurrences from the last two local scans of the same trusted folder. Switching roots or clearing diagnostics discards that in-memory pair. Use desktop history to verify advisory outcomes.
- **Dependency Radar: Cancel Scan**
- **Dependency Radar: Clear Diagnostics**
- **Dependency Radar: Open Credits**

## Attribution & Support

Created by **Phil On** — [https://philon.net](https://philon.net)

Support development voluntarily: [Support on Ko-fi](https://ko-fi.com/philon1988) (`https://ko-fi.com/philon1988`)

Licensed under [Apache-2.0](LICENSE). See the bundled THIRD-PARTY.md for dependency notices.
