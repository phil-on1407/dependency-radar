# 09 · Complete npm v2/v3 resolution

02 · Repository scanning and data quality

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 09` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Bound repository discovery](08-discovery.md). Read its receipt for residual risks.

**Where to work** — crates/parsers/npm, fixtures/npm, docs/SUPPORT.md. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-parse](../.agents/skills/radar-parse/SKILL.md)
- [radar-verify](../.agents/skills/radar-verify/SKILL.md)

## Implementation

1. Add v2 packages-map handling without double-counting legacy dependency fields. Support scoped names, aliases, peer and optional dependencies, workspace links, hoisting and multiple lockfiles.
2. Trace mixed dev/runtime paths. Keep private registry, file, git and ambiguous references distinct from public names, even with equal names. Mark unresolved ranges and missing lockfiles.
3. Include source spans for actionable diagnostics. Document unsupported v1 and uncertain peer contexts.

## Acceptance evidence

- [ ] Test overlapping peer contexts, local aliases, mixed scopes, nested duplicates, public/private collisions and a manifest-only folder.
- [ ] Compare expected graphs with saved trusted reference results and assert unsupported inputs never appear checked.

## Close this step

Edit `context/progress/09.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 09` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Check installed package drift](10-local-drift.md).
