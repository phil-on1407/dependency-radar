# 21 · Build Findings and Risk Inspector

04 · Desktop workflows and upgrade verification

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 21` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Add a focused dependency graph](20-why-installed.md). Read its receipt for residual risks.

**Where to work** — apps/desktop, packages/ui, crates/core. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)
- [radar-advisory](../.agents/skills/radar-advisory/SKILL.md)
- [radar-compare](../.agents/skills/radar-compare/SKILL.md)

## Implementation

1. Render a compact sortable findings table with package, impact, source severity, path count, available fix and scope. Add filters for workspace, environment, severity, fix status, KEV and coverage.
2. Show the selected path, observed installation, affected range, conditions, affected process, remaining unknowns, dated intelligence and upstream references. Keep severity separate from evidence of actual use.
3. Generate deterministic English risk explanations without an AI key. Provide the next review action, a safe validated link and an equivalent local-only state. Handle non-CVE advisories.

## Acceptance evidence

- [ ] Use the design reference to find the remaining path in B without a terminal. Repeat after filtering and navigating back.
- [ ] Verify the locked-only, installed-different and insufficient-evidence cases never imply compromise. Check malicious text renders inertly.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/21.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 21` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Implement the upgrade planner](22-upgrade-planner.md).
