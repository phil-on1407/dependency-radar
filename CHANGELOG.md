# Release notes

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
