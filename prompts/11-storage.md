# 11 · Persist projects and atomic snapshots

02 · Repository scanning and data quality

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 11` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Check installed package drift](10-local-drift.md). Read its receipt for residual risks.

**Where to work** — crates/storage, crates/core, apps/desktop. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-desktop](../.agents/skills/radar-desktop/SKILL.md)
- [radar-contracts](../.agents/skills/radar-contracts/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Add SQLite migrations, a project registry, scan metadata, immutable snapshots, source provenance and settings. Separate sensitive local root mappings from portable reports. Design independent retention for scans and cache.
2. Use transactions to publish completed records, keep partial coverage explicit, and prevent a canceled job replacing the last good snapshot. Support delete-project and clear-cache separately.
3. Add restart recovery, migration rollback tests, busy-database handling and a small migration guide.

## Acceptance evidence

- [ ] Simulate interruption halfway through a write, disk error and reopening an earlier schema. Verify the previous valid snapshot survives.
- [ ] Check no raw lockfiles, provider credentials or source code are stored. Deleting one project must not remove its files or another project.

## Close this step

Edit `context/progress/11.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 11` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Build the local scan and consent workflow](12-scan-modes.md).
