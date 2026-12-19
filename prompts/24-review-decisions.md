# 24 · Add local risk review decisions

04 · Desktop workflows and upgrade verification

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 24` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Compare real scans and verify fixes](23-compare.md). Read its receipt for residual risks.

**Where to work** — crates/storage, crates/core, apps/desktop. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-compare](../.agents/skills/radar-compare/SKILL.md)
- [radar-desktop](../.agents/skills/radar-desktop/SKILL.md)
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)

## Implementation

1. Keep review status separate from technical status. Add a scoped exception with reason, owner, timestamp and expiry. Make the effective scope visible before save.
2. Offer renewal, removal and a history view with a redacted audit entry. Show expired exceptions again and keep suppressed findings available in the filter and reports.
3. Prevent a decision for one workspace, version or advisory from muting unrelated instances. Make effective policy visible during comparison.

## Acceptance evidence

- [ ] Test expiry with a fake clock, a changed version, alias conflicts, revocation and reopening the project.
- [ ] Prove an accepted risk does not become a resolved CVE. Validate no exception details are included in AI requests by default.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/24.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 24` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Export portable JSON and Markdown](25-report-export.md).
