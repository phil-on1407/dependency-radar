# 22 · Implement the upgrade planner

04 · Desktop workflows and upgrade verification

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 22` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Build Findings and Risk Inspector](21-risk-inspector.md). Read its receipt for residual risks.

**Where to work** — crates/core/planner, apps/desktop, crates/cli. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-compare](../.agents/skills/radar-compare/SKILL.md)
- [radar-advisory](../.agents/skills/radar-advisory/SKILL.md)
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)

## Implementation

1. Find supported fixed candidates on the relevant release branch. For direct constraints show lockfile-only possibility versus manifest change. For transitive dependencies enumerate parent ranges blocking each candidate.
2. Group estimated remediation by direct parent. Explain peer constraints, runtime requirements, major changes, touched workspaces and relevant regression areas. Preserve the upstream link when no fix is established.
3. Recheck a proposed version against all available advisories under existing consent. Label unavailable checks and assumptions. Produce a plan without modifying the target.

## Acceptance evidence

- [ ] Test a blocker on one of two paths, a major-only option, a candidate with another advisory and a missing fix.
- [ ] Ensure a parent release is never invented. Verify previewing the plan leaves dependencies and project files unchanged.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/22.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 22` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Compare real scans and verify fixes](23-compare.md).
