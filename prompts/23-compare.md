# 23 · Compare real scans and verify fixes

04 · Desktop workflows and upgrade verification

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 23` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Implement the upgrade planner](22-upgrade-planner.md). Read its receipt for residual risks.

**Where to work** — crates/core/compare, crates/storage, apps/desktop, crates/cli. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-compare](../.agents/skills/radar-compare/SKILL.md)
- [radar-contracts](../.agents/skills/radar-contracts/SKILL.md)
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)

## Implementation

1. Extend the sample comparison to persisted snapshots and optional user-selected replacement lockfiles. Normalize paths within a project and reconcile scopes, identities and advisory versions.
2. Display introduced, remaining, resolved in lockfile, withdrawn, scope changed and unverified categories. Separate newly disclosed issues from newly installed dependencies and expose residual local drift.
3. Add before/after path detail, baseline selection, comparison export model and an explicit rescan action. Preserve historical evidence when re-evaluating against newer data.

## Acceptance evidence

- [ ] Run A to B, B to C and B to D plus a moved affected package, removed workspace and unchanged lock with a new advisory.
- [ ] Check an older installed copy stays visible after C. Verify a source outage cannot appear as remediation.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/23.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 23` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Add local risk review decisions](24-review-decisions.md).
