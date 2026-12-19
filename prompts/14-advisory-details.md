# 14 · Resolve records and normalize advisory identity

03 · Vulnerability intelligence

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 14` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Implement OSV batch lookups](13-osv-batch.md). Read its receipt for residual risks.

**Where to work** — crates/advisory, crates/core, fixtures/osv. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-advisory](../.agents/skills/radar-advisory/SKILL.md)
- [radar-contracts](../.agents/skills/radar-contracts/SKILL.md)

## Implementation

1. Load details by validated advisory ID and modified timestamp. Keep the source record, validated URLs, severity evidence and exact package scope separate from UI summaries.
2. Group aliases conservatively for the matching ecosystem and package. Keep related records distinct, retain advisories without a CVE and handle conflicting or withdrawn records explicitly.
3. Implement affected intervals with ecosystem-specific comparison, explicit versions, multiple branches, prereleases, introduced, fixed, last_affected and limit. If local interpretation conflicts with the source, flag review.

## Acceptance evidence

- [ ] Test same package name in two ecosystems, one withdrawn alias and an active peer, disputed aliases, no-CVE entries and multiple fix lines.
- [ ] Assert no invented patch from last_affected, limit or a version from another package. Missing detail keeps a visible unresolved hit.

## Close this step

Edit `context/progress/14.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 14` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Add freshness, cache and manual refresh](15-cache.md).
