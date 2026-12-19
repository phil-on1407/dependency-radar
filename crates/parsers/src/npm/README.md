# npm lockfile v2/v3 parser

| Feature | Status | Notes |
|---|---|---|
| `lockfileVersion: 2` (`packages` map) | Supported | Legacy `dependencies` tree is ignored when `packages` is present (zero double-counting) |
| `lockfileVersion: 3` (`packages` map) | Supported | Pure data parsing of root `""` and all physical entries |
| Nested-before-ancestor resolution | Supported | Resolves `parent/node_modules/dep`, walking up to root |
| Duplicate copies & hoisted diamonds | Supported | Preserves distinct occurrences and shared multi-parent routes |
| Mixed dev/runtime scope propagation | Supported | Distinct effective scope per route from root |
| `npm:` aliases & `name` overrides | Supported | Keeps `originalName` (alias) distinct from `canonicalName` |
| Workspaces & `link: true` entries | Supported | Resolves link pointers to physical workspace entries |
| Peer & optional dependencies | Supported (partial confidence when overlapping) | Multiple peer versions or missing peers emit `uncertain_peer_context` |
| Public / private / git / local / ambiguous | Supported | Only `registry.npmjs.org` classifies as `public_registry` |
| Manifest-only folder (no lockfile) | Supported (unresolved) | Emits `ResolvedVersion::Unresolved` and `missing_lockfile` warning |
| Multiple lockfiles in one repository | Supported | Combined with workspace-scoped deterministic IDs |
| `lockfileVersion: 1` | Unsupported | Rejected explicitly with `unsupported_lockfile_version` issue |
