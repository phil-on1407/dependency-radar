# Adapter support register

These are planned targets. Replace Planned only after fixture and integration tests. Add exact supported format versions, exclusions, scope semantics, source classification and evidence paths.

| Step | Inventory | Required distinction | Status |
|---|---|---|---|
| 04, 09 | npm v2/v3 | Physical copy, logical path, workspace and alias | Supported (v2/v3 packages map without double-counting, aliases, workspaces, mixed scopes, overlapping peer warnings, manifest-only unresolved, v1 explicitly unsupported) |
| 40 | RubyGems | Platform variant and source kind | Supported (Gemfile.lock GEM/GIT/PATH/PLATFORMS/DEPENDENCIES, distinct platform variants, pre-release versions, local path & git classification, unknown Bundler groups preserved; Gemfile never evaluated) |
| 41 | pnpm | Importer, snapshot and peer context | Planned |
| 42 | Yarn Classic and modern | Selector, locator and workspace | Planned |
| 43 | Composer | Provided versus actual package | Planned |
| 44 | uv and Poetry | Marker, group and environment | Planned |
| 45 | Cargo | Registry, selected features and target | Planned |
| 46 | Go | Selected version versus checksum entry | Planned |
| 47 | Maven and Gradle | Resolved graph versus declaration | Planned |
| 48 | NuGet | Framework and runtime target | Planned |
| 49 | Dart and Flutter | Inventory versus proven dependency edges | Planned |
| 51 | CycloneDX | Built artifact versus source repository | Planned |

Each adapter needs a versioned fixture, malformed input, unknown source, unresolved range, duplicate identity, platform or optional variant if applicable, explicit OSV mapping, comparison tests, offline behavior and parity across surfaces. When a format provides only a flat inventory, do not infer parentage.
