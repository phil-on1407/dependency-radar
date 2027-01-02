# Security Policy

## Reporting a Vulnerability

Please report suspected security vulnerabilities privately rather than opening a public issue.

- **Contact**: Phil On via [https://philon.net](https://philon.net)
- **What to include**: affected version (`philon-radar version --json`), OS/arch, minimal synthetic reproduction steps (do **not** send real secrets, private lockfiles, or customer source code), and expected vs. observed behavior.
- **Response target**: acknowledgment within 7 days followed by coordinated disclosure after a fix is verified.

## Threat Model & Untrusted Inputs

Dependency Radar treats every scanned repository, manifest, lockfile, advisory payload, report import, and optional AI response as **untrusted data**:

- Scanned projects are **never** executed, installed, built, or modified.
- Approved file reads are bounded to canonicalized project root handles; symlink escapes and `.env*` / key files are blocked.
- Local-only mode performs **zero outbound requests**. Online advisory lookups and optional AI calls require explicit per-project/user consent in the Rust backend.
- Secrets, tokens, private package names, and absolute host paths are rejected from outbound previews and scrubbed from default portable exports and audit notes.
- External links open strictly via validated `https://` URLs without trackers or credentials.

## Supported Versions

| Version | Status |
| --- | --- |
| `1.2.x` | Current release line. Security fixes are developed on `main`. |
| `1.1.x` | Supported. |
| `1.0.x` | Supported. See the v1.1 release notes before changing the offline index. |
| `0.1.0` | Superseded local builds. Upgrade to v1.2.2. |
