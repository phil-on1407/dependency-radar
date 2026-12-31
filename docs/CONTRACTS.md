# Engineering contracts

## Ownership

| Path to create | Responsibility |
|---|---|
| crates/core | Models, evidence rules, graph projections, planning, comparison, reporting and application services |
| crates/parsers | Data-only inventory adapters with explicit supported formats |
| crates/local | Bounded discovery, watched files and optional observed package metadata |
| crates/advisory | Public source adapters, normalization, offline index and enrichment |
| crates/storage | SQLite repository, migrations, retention and immutable scan snapshots |
| crates/ai | Optional provider adapters, trusted secret boundary and response validation |
| crates/cli | Versioned JSON transport, CI policy and human output |
| apps/desktop | Tauri capabilities and React presentation using Vite and TypeScript |
| apps/vscode | VS Code and Cursor integration using the packaged CLI |
| packages/contracts and packages/ui | JSON Schema, TypeScript boundary and reusable presentation components |

Keep domain models independent of GUI, network and storage. Use interfaces for clock, files, advisory data and secrets. Adapters depend on core types. Assemble services at the command boundary. Use an application-level orchestrator if needed to avoid cyclic crate imports. Avoid a local HTTP daemon.

## Required data

- Scan — stable project key, scope and lockfile hashes, parser version, start/end timestamps, mode, per-source revision and freshness, counts, failures and cancellation status.
- Occurrence — stable relative locator, workspace, ecosystem, original name, canonical name, exact version or unresolved constraint, source classification, target platform and optional observation.
- Edge — parent, target or unresolved reason, requested name and range, kind, source location and confidence. Directness and scope depend on the path from a root.
- Advisory — source ID, validated aliases, modified/withdrawn times, affected entries, severity type and value, references and evidence provenance.
- Finding — project, ecosystem, canonical package, advisory identity, versions and paths, evidence state, optional patch candidates, unknowns, review status and local installation state.
- Exception — technical identity, workspace or scope, rationale, owner, expiry, decision history. Keep review decisions separate from technical results.
- Comparison — A, B, effective evidence revisions, equivalent-scope flag, paths remaining, changes, unknowns, source changes and local drift.

Count advisory groups, distinct affected versions keyed by ecosystem, canonical package and exact version, physical occurrences and logical routes independently. Only deduplicate outbound lookups by approved ecosystem, normalized public name and exact version under the same source policy. Avoid collisions between two registries. Do not put absolute paths into portable IDs. Mark capped path counts as lower bounds.

The primary severity follows source order. Preserve every supplied vector. When a CVSS 3.0, 3.1 or 4.0 vector is available without a numeric score, derive its base score locally on ingestion and snapshot reads. Zero has its own band. Unsupported vectors remain unscored. Recompute eligible SEMVER patch candidates from the matching ecosystem, package and affected interval.

## Coverage and comparison

For each query key record one of checked, excluded, unsupported, unresolved, stale or failed, plus the exact reason. Retain last-known evidence separately. The lookup denominator includes checked, failed and pending public keys. Track inventory gaps and excluded origins separately. Incomplete pagination preserves known matches with a failed key and partial coverage. Distinguish missing enrichment from a missing primary match. Advisory absence needs successful complete matching. A failed details call keeps the hit pending. Unsupported or missing data is never a verified negative.

Offline scans emit a source per requested ecosystem, such as `offline-osv/npm`. The revision is the reviewed feed digest. Missing sources report unavailable with no revision. Expired feeds mark their keys stale. In protocol v1, `staleCount` is a subset of `failedCount`. Count each failed lookup once in the denominator and in unchecked totals. Historical scans can carry the single `offline-osv` source and failed entries for expired data.

Compare like-for-like identities across scans before comparing locations. Version moves or alias changes must not close an ongoing issue. If the source changed, re-evaluate A and B against a common revision when possible. Separate newly disclosed, withdrawn and changed-scope results. Declare resolved in lockfile only when every relevant path is accounted for and current checks support that conclusion. Preserve installation drift separately.

## Protocol v1 design

Use versioned JSON with schemaVersion, requestId, scanId, status, coverage, payload and issues. Reject unknown major protocol versions cleanly. Use one bounded final JSON result in noninteractive mode. Keep diagnostics on stderr. If streaming is needed use a separate negotiated JSON-lines mode. Version all event shapes. Drop stale progress and late responses for a canceled or changed project. Check paths before resolving any file link.

CLI exit codes in descending precedence when several apply: 130 for cancellation, 1 for invalid input or fatal runtime error, 3 for materially incomplete coverage, 2 for a complete evaluation that fails an explicit CI policy, 0 for complete evaluation without policy failure. Presence of findings alone is not a command failure. Inventory-only success may return 0 with advisory coverage marked not requested. A requested but unavailable advisory check is incomplete. Define this in subprocess tests.

## Package upgrade review

Group by ecosystem and canonical package, then by locked version. Evaluate every recorded applicable SEMVER interval at the proposed version, including regressions that start after the locked version. Advance using a fixed event only for an interval containing the current candidate. Unsupported or incomplete evidence yields no joint target. A shared target is projected onto a protocol v1 finding only if all its affected versions have the same candidate. The stored scan remains immutable.

Every recorded incoming parent and peer constraint contributes to the release decision. A blocked range wins over an unknown one, and unknown evidence prevents a recommendation. An explicit target lookup must complete without any match. An unavailable check cannot be treated as a negative. Checking a proposed version never establishes installation or availability.
