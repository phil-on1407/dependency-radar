# Adapter support register

These are planned targets. Replace Planned only after fixture and integration tests. Add exact supported format versions, exclusions, scope semantics, source classification and evidence paths.

| Step | Inventory | Required distinction | Status |
|---|---|---|---|
| 04, 09 | npm v2/v3 | Physical copy, logical path, workspace and alias | Supported (v2/v3 packages map without double-counting, aliases, workspaces, mixed scopes, overlapping peer warnings, manifest-only unresolved, v1 explicitly unsupported) |
| 40 | RubyGems | Platform variant and source kind | Supported (Gemfile.lock GEM/GIT/PATH/PLATFORMS/DEPENDENCIES, distinct platform variants, pre-release versions, local path & git classification, unknown Bundler groups preserved; Gemfile never evaluated) |
| 41 | pnpm | Importer, snapshot and peer context | Supported for lockfile 9.0 within the limits below |
| 42 | Yarn Classic and modern | Selector, locator and workspace | Supported within the profile below |
| 43 | Composer | Provided versus actual package | Supported within the profile below |
| 44 | uv and Poetry | Marker, group and environment | Supported within the profile below |
| 45 | Cargo | Registry, selected features and target | Supported within the profile below |
| 46 | Go | Selected version versus checksum entry | Supported within the profile below |
| 47 | Maven and Gradle | Resolved graph versus declaration | Supported within the profile below |
| 48 | NuGet | Framework and runtime target | Supported within the profile below |
| 49 | Dart and Flutter | Inventory versus proven dependency edges | Supported within the profile below |
| 51 | CycloneDX | Built artifact versus source repository | CycloneDX JSON 1.6 public component export and local 1.6 or 1.7 build comparison |
| 64 | Python pylock 1.0 | File, marker and optional dependency references | [Supported profile](#python-pylock-10) |

Each adapter needs a versioned fixture, malformed input, unknown source, unresolved range, duplicate identity, platform or optional variant if applicable, explicit OSV mapping, comparison tests, offline behavior and parity across surfaces. When a format provides only a flat inventory, do not infer parentage.

### pnpm lockfile coverage

| Format or evidence | Handling |
|---|---|
| `lockfileVersion: '9.0'` | Importer roots, package metadata and exact snapshot references. Keep peer and patch suffixes in occurrence identities. Use the npm ecosystem and the base SemVer for OSV. |
| Partial evidence | Missing workspace links or snapshot data leave diagnostics and available inventory. Integrity alone cannot identify the public registry. |
| Other versions | Unsupported. Older package maps use different keys and may embed dependency edges. Do not infer v9 snapshots. |
| YAML features | Reject anchors, aliases, tags, merge keys, duplicate keys and multiple documents. Never open referenced workspace files or patches. |

The reader accepts up to 16 MiB, 500,000 YAML events, 32 nesting levels, 2 KiB per mapping key and 64 KiB per scalar value. Each importer starts a route. Runtime, development and optional declarations retain their scopes. A link resolves only to a declared importer within the lockfile. A patch hash distinguishes a snapshot but cannot establish whether it fixes an advisory. The scanner does not read patch contents or infer installed copies in the pnpm virtual store.

Only an explicit HTTPS tarball under the matching package path at `registry.npmjs.org` qualifies for public lookup after consent. Integrity-only resolutions stay unknown. Private registries, directories and git sources stay outside public queries. Missing references retain the requested name and source line. Incomplete scans return CLI exit 3 with the inventory still available.

In [the v9 fixture](../fixtures/pnpm/pnpm-lock.yaml), `apps/a` requests the alias `widget` at runtime and `apps/b` uses `@demo/widget` for development. The two snapshots use different host peers, share one patched child and produce one public key, `npm/@demo/widget@2.0.0`. Both importers link to `packages/local`. The [malformed sample](../fixtures/pnpm/malformed.yaml) exercises failure isolation.

Format references are the [pnpm file types](https://github.com/pnpm/pnpm/blob/main/lockfile/types/src/lockfileFileTypes.ts) and [dependency path rules](https://github.com/pnpm/pnpm/blob/main/packages/dependency-path/src/index.ts).

### Additional reader profiles

| Input profile | Supported evidence | Partial or excluded evidence |
|---|---|---|
| [Yarn v1](https://classic.yarnpkg.com/en/docs/yarn-lock/) and [modern Yarn](https://yarnpkg.com/advanced/lexicon) metadata 4, 6, 8 | Exact descriptor groups, npm aliases, workspace and virtual locators | No PnP execution. Missing manifests, patch, portal and unsupported protocols cannot establish public identity. |
| [Composer 2](https://getcomposer.org/doc/04-schema.md) | Locked and dev packages, aliases, provide and replace | Ambiguous providers and dev branches stay unresolved. PHP and extension constraints are platform evidence. |
| [uv v1](https://docs.astral.sh/uv/concepts/projects/layout/) and [Poetry 2.0/2.1](https://python-poetry.org/docs/basic-usage/) | PEP 440 versions, groups, extras and markers | Environment selection is unknown. Editable and non-default registries remain local. |
| [Cargo 3/4](https://doc.rust-lang.org/cargo/guide/cargo-toml-vs-cargo-lock.html) | Name, version and source, workspace members | Feature and target activation cannot be inferred. |
| [Go modules](https://go.dev/ref/mod) | Module requirements, workspace members and saved build lists | Checksums never select versions. No inference of package usage or toolchain installation. |
| [Maven POM 4.0.0](https://maven.apache.org/pom.html) and [Gradle single lock](https://docs.gradle.org/current/userguide/dependency_locking.html) | Declared coordinates, properties, configurations and exported relationships | No effective POM evaluation, external entities or build script execution. |
| [NuGet locks 1/2](https://learn.microsoft.com/en-us/nuget/consume-packages/package-references-in-project-files) | Per-framework and runtime resolution | Feed attribution requires explicit provenance. No project evaluation. |
| [Dart pub](https://dart.dev/tools/pub/glossary) modern package map | Direct, dev, transitive, hosted, SDK, path and git | Flat transitive entries require a saved graph for parentage. |

### Optional local evidence

- Go accepts a co-located `go-build-list.json` with `mainModule`, `workspace` set to `.` and `modules` containing Go module JSON objects (Path, Version and optional Replace). The main module must match go.mod. A sum can annotate a selected module. Relative go.work use directives apply workspace replacements to discovered member modules only. Missing members reduce coverage. Resolution still needs a per-module list. No Go command is executed.
- JVM accepts `jvm-graph.json` with format 1, build `gradle` or `maven`, an edges array of from/to pairs, and either Gradle roots (group:artifact:version) or Maven versions keyed by group:artifact. A disconnected component makes the graph incomplete even if all versions are present.
- Use `assets --input project.assets.json` for NuGet 3 restore evidence. Pub accepts a saved `pub-deps.json` with root and packages (name, version and dependency names). The scanner never runs exporters.
- Offline feeds contain source `OSV`, ecosystem, generated (RFC 3339), license, complete (true) and records (OSV JSON array). Limits are 16 MiB input, 32 MiB expanded, 20,000 records and 1 MiB per entry. Use `index preview --db INDEX --input FEED`, verify the SHA-256 independently, then `index import --db INDEX --input FEED --sha256 DIGEST`. Repeat for other ecosystems using the same database. Use `scan --path ROOT --mode offline-index --index INDEX`. Keep the index outside scanned projects.
- `index status --db INDEX` lists the last import per ecosystem as `active`, including imports retained from v1.0. A feed expires seven days after generation. A missing or expired ecosystem leaves its versions unchecked and returns exit 3 on a partial scan. Conflicting advisory IDs across relevant feeds stop the scan because protocol v1 retrieves advisory details by ID. Each import retains up to three generations per ecosystem within 128 MiB of stored feed bytes. SQLite overhead and temporary writes require extra space. `index clear --db INDEX` clears all ecosystems.
- Offline comparisons use SemVer for npm, crates.io, Pub without build metadata and Go (strip leading v), PEP 440 for PyPI, four-part numeric and case-insensitive prerelease order for NuGet, numeric releases only for Maven, Packagist and RubyGems. Unsupported branches or limits cannot produce a verified negative. No hosted dataset ships with this build.

### Build evidence

Use Reports or `sbom --input SCAN.json --artifact NAME` to produce a [CycloneDX 1.6](https://github.com/CycloneDX/specification/blob/1.6/schema/bom-1.6.schema.json) document. Supply `--build BUILD.json` for a local comparison of a CycloneDX 1.6 or [1.7](https://cyclonedx.org/docs/1.7/json/) JSON file up to 16 MiB. The reader compares up to 50,000 top-level components. It does not validate the entire specification or expand nested components or services.

The profile requires `metadata.timestamp` and a matching application name with a unique bom-ref. Each dependency row must reference a known component or the application once. Each `dependsOn` list must contain unique, known references. A missing row or omitted list leaves `graphComplete` false. An explicit empty list declares no dependencies for that row. Other relationships such as `provides` are outside the comparison.

Only unqualified, versioned PURLs of known types participate in version-set differences. Unknown coordinates remain unresolved. Export contains exact public packages and edges between included components only. Missing edges never imply execution or the absence of a dependency. Build evidence is not merged into source scans.

### Python pylock 1.0

| Input | Coverage |
|---|---|
| [PEP 751](https://packaging.python.org/en/latest/specifications/pylock-toml/) in `pylock.toml` or `pylock.NAME.toml` | ASCII letters, digits, hyphen and underscore in NAME. Each file is independent. Read locked packages, normalize names and PEP 440 versions and retain marker variants. |
| Dependency tables | Resolve a name or name plus version only when unique in this file. Missing lists, missing targets, ambiguous variants and other selectors mean partial coverage. An explicit empty list declares no package dependencies. Project roots, active environments, extras and installation remain unknown. |
| Source | Only exact versions with public PyPI artifact evidence qualify for advisory review. Keep other indexes, local paths, VCS, direct archives and unknown origins out of lookups. |
| Unsupported | Other lock versions and malformed input leave a gap. The inventory reader does not validate distributions, verify artifact hashes or install packages. |
