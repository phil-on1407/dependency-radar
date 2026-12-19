# 10 · Check installed package drift

02 · Repository scanning and data quality

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 10` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Complete npm v2/v3 resolution](09-npm-resolution.md). Read its receipt for residual risks.

**Where to work** — crates/local, crates/core, apps/desktop. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-scanner](../.agents/skills/radar-scanner/SKILL.md)
- [radar-compare](../.agents/skills/radar-compare/SKILL.md)

## Implementation

1. Provide a distinct opt-in local installation check. Read only expected package.json metadata under approved node_modules paths, respecting the same boundary checks.
2. Compare observed identity, source evidence and version with the lock. Track matched, different, not found in scope, unreadable and unchecked. Model a separate lookup key for a proven public observed version.
3. Show lockfile and observed versions side by side. Carry mismatches forward independently of later lockfile fixes.

## Acceptance evidence

- [ ] Test missing node_modules, a nested mismatched copy, unreadable metadata, an alias and an out-of-root link.
- [ ] Demonstrate that a clean lockfile cannot hide an older installed copy, and a missing local file does not prove machine-wide absence.

## Close this step

Edit `context/progress/10.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 10` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Persist projects and atomic snapshots](11-storage.md).
