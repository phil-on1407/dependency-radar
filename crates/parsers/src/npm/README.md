# npm lockfile v3 parser (step 04 slice)

| Feature | Status | Notes |
|---|---|---|
| `lockfileVersion: 3` `packages` map | Supported | Pure data parsing of root `""` and all `node_modules/...` physical entries |
| Nested-before-ancestor resolution | Supported | Resolves `parent/node_modules/dep`, walking up to root `node_modules/dep` |
| Duplicate physical copies | Supported | Preserves distinct occurrences even for equal `(name, version)` |
| Hoisted shared node (diamond) | Supported | One physical occurrence referenced by multiple parent routes |
| Dependency cycles | Supported | Path-local visited set guarantees termination |
| Reverse edges and per-path scope | Supported | Propagates `runtime` / `dev` / `optional` / `peer` per route |
| Scoped packages (`@scope/name`) | Supported | Extracts scoped name from trailing `node_modules/` segment |
| Missing dependency targets & bad JSON | Supported | Emits structured `DiagnosticIssue` and `EdgeTarget::Unresolved` |
| `lockfileVersion: 2` fallback | Planned (step 09) | Rejected explicitly with structured issue in step 04 |
| `npm:` aliases, workspaces, overrides, link entries | Planned (step 09) | Full npm v2/v3 resolution completed in step 09 |
| `lockfileVersion: 1` | Unsupported | Out of scope for this parser |
