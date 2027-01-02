# Release notes

## [v1.2.2](https://github.com/phil-on1407/dependency-radar/releases/tag/v1.2.2)

- Scan Python `pylock.toml` and named locks across desktop, CLI and the bundled editor scanner. Review changes in a replacement lockfile locally.
- Follow unambiguous dependency references even when only a name is recorded. Missing lists and ambiguous references leave coverage incomplete. See [v1.2.2 downloads](docs/releases/v1.2.2.md#downloads).

## [v1.2.1](https://github.com/phil-on1407/dependency-radar/releases/tag/v1.2.1)

- Compare a CycloneDX 1.7 or 1.6 build JSON file against a lockfile scan in Reports or the CLI. Export stays at 1.6.
- Keep version differences visible when a dependency list is missing. Mark the graph incomplete and reject malformed lists or duplicate references. See the [v1.2.1 downloads](docs/releases/v1.2.1.md#downloads).

## [v1.2](https://github.com/phil-on1407/dependency-radar/releases/tag/v1.2)

- Inspect network activity for your macOS processes without opening a project. Select a time window, compare observed upload and download totals, inspect peer IPs and review transfer patterns.
- Start explicitly, pause without counting intervening traffic and stop from any tab. Activity stays in memory for up to 15 minutes. No packet contents, URL inspection or online enrichment.
- Follow the illustrated [offline scan](README.md#check-offline-coverage) and [Network](README.md#network-preview-on-macos) guides. See the [v1.2 downloads](docs/releases/v1.2.md#downloads).

## [v1.1](https://github.com/phil-on1407/dependency-radar/releases/tag/v1.1)

- Check mixed projects against one local OSV feed per ecosystem in desktop and CLI. Preview missing or stale feeds before a desktop scan and keep verified results from other ecosystems.
- Count stale lookups once in Overview. An unrelated feed update no longer invalidates a package's offline target check.
- In Settings, review and remove all generations for one ecosystem while keeping other feeds and saved scans. Changing the selected generations invalidates the confirmation.
- Select a read-only OSV SQLite index for one trusted VS Code scan. See each ecosystem's freshness alongside findings.
- Use Overview to inspect missing versions, manage feeds, locate the approval controls and retry transient errors. See the [v1.1 downloads](docs/releases/v1.1.md#downloads).

## [v1.0](https://github.com/phil-on1407/dependency-radar/releases/tag/v1.0)

Dependency Radar 1.0.0 is the first public release. See the [original download table](docs/releases/v1.0.md#downloads).

- Scan local repositories and public GitHub projects. Review exactly which public versions go to OSV or use an imported offline index.
- Follow direct and transitive paths, inspect CVE scores, review compatible fixes and compare a fresh scan with a baseline.
- Group a project's confirmed findings into one local patch prompt. Core workflows require no AI account or key.
- Use scoped review decisions, opt-in private notifications, Markdown and JSON reports, CycloneDX exports and SARIF policy checks.

macOS packages use ad hoc signing without notarization. Windows, Linux and VSIX downloads are unsigned. Verify the file against the release checksum list before installation.

## 0.1.0 build 9 · 2026-12-20 · local release candidate

- Enable system notifications per open project, mute alerts and retain a private in-app fallback.
- Switch projects without leaving Findings or Dependencies. Review constraints, compare paths and copy a local project patch prompt grouped by package.
- Save reviewed JSON or Markdown. Compare replacement lockfiles in memory. Inspect scoped and expired review decisions.
- Approve live OSV checks from the CLI or editor and use the 24-hour desktop cache. Review optional AI requests separately.
- Stop canceled analysis before reporting completion. Verify package notices, extracted CLI identity and minimum core coverage.

See [release status](docs/STATUS.md) for verification limits. Build 9 packages are unsigned for distribution and have no automatic updater.

## 0.1.0 local candidate · 2026-12-19

- Inventory includes Yarn, Composer, Python, Cargo, Go, JVM, NuGet and Dart profiles alongside npm, Ruby and pnpm. See the support register before relying on graph completeness.
- Review and import an ecosystem-specific OSV feed for offline matching. Inspect exact approved keys before project-scoped OSV refresh.
- Compare a CycloneDX build inventory, inspect possible JS/TS use locally and generate SARIF with a reviewed CI policy.
- Review stored projects in Portfolio. Missing or partial evidence leaves previous alerts visible.
- Desktop visits only real projects. Scan progress, file checksums and separate View saved and Rescan controls make the origin of each result visible. The CLI keeps isolated A–D diagnostics under an explicit command.
- The English README includes installation, real-project usage and the owner-supplied cover image.

This candidate is for local engineering review. Public distribution, automatic updates, signing and marketplace submission are disabled. See docs/PARITY.md for unavailable features.
