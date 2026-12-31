# Product brief

A developer opens a local folder, follows a vulnerable transitive dependency to the direct parent they control, reviews the smallest credible fix, then verifies the remaining paths. Keep core analysis free, open source, private by default and useful without AI. No central account, hosted backend or telemetry is required.

## Main workflow

1. Choose a repository or the isolated sample. Inspect discovered lockfiles and unsupported formats. Choose local inventory, an imported offline index or an authorized online lookup. A local scan can use cached evidence and must show its age.
2. Search the dependency tree, expand a parent or select Why installed? for a focused graph. Identify exact versions, scopes, supporting files, aliases, missing edges and mixed dev/runtime paths.
3. Review the priority list. Preserve upstream severity, known exploitation and forecast as separate facts. Inspect the affected condition, current evidence, process that might be involved and what still requires investigation.
4. Group candidate fixes by direct parent. Inspect constraints and upgrade risks, save a baseline and let the developer update their own project. Compare a fresh snapshot. Show remaining paths and unverified data even if another path is fixed.
5. Export redacted evidence or draft a local issue. Subscribe to local changes and optional advisory refreshes while the app is running.
6. Optionally configure AI assistance, install the standalone editor extension or use the CLI in CI. A provider outage must leave the normal workflow operational.
7. On macOS, optionally open Network without a project and allow a local, temporary session. Inspect observed process transfers and numeric peers. Network activity cannot establish that a dependency was used or that a device was compromised. Keep this session independent of scans, reports, monitoring preferences and provider permissions.

## Product boundaries

- Show repository evidence, optional installed-package observation and optionally supplied build evidence. Static references alone cannot prove an exploitable path. Treat developer machines, build runners and deployments separately. No full-device scan, exploit verification, automatic dependency edits or arbitrary command runner.
- No implicit disclosure of private names or raw lockfiles. No automated repository publication or ticket sending. No donation interrupt, premium gate or data upload for basic use.
- Use Dependency Radar provisionally. A separate [project uses the name](https://github.com/MagicZebraLtd/dependency-radar). Do not send users to its installer. Keep name and package identifiers configurable.
- Creator credit must say **Created by Phil On** with [philon.net](https://philon.net). Include [Support on Ko-fi](https://ko-fi.com/philon1988) on About & Credits, in the editor and README.
- The first beta targets macOS, Windows, Ubuntu and npm v2/v3 via desktop and CLI. The complete plan includes editor parity, optional AI, additional ecosystems, offline data, build evidence and portfolio review. Track coverage honestly in SUPPORT.md.

## Success measures

A developer can see which branch still needs a change in the B sample in at most three deliberate actions from Overview. A failed check never silently becomes zero findings. Complete local-only workflows send no external traffic. Identical inputs and source revisions produce identical normalized output across supported surfaces. Core line coverage target is at least 85%. Measure the 5,000-node parse-plus-graph p95 against a three-second target on a recorded reference host. These are proposed acceptance targets.
