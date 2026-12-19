# 55 · Check feature parity and handoff recovery

10 · Final checks and packaging

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 55` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Build the multi-project dashboard](54-portfolio.md). Read its receipt for residual risks.

**Where to work** — docs/SUPPORT.md, docs/RELEASE-MATRIX.md, integration tests, context. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-verify](../.agents/skills/radar-verify/SKILL.md)
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)
- [radar-resume](../.agents/skills/radar-resume/SKILL.md)

## Implementation

1. Trace every entry of prompts/INDEX.md to real code and acceptance evidence. Add regression tests for discrepancies across CLI, desktop, VS Code and Cursor where those surfaces promise the same capability.
2. Rehearse a clean checkout and an interrupted session using temporary copies. Verify mirrored skills and handoff artifacts are consistent. Document intentional surface differences and any remaining gaps.
3. Exercise A/B/C/D, scoped permissions, offline index, local drift, BYOK errors, each supported format, long labels, keyboard use, CI outputs and portfolio filters. Record test environments accurately.

## Acceptance evidence

- [ ] Produce a feature-by-surface matrix with working, partial, unsupported or unverified status. Fix any reproducible high-impact discrepancies.
- [ ] Confirm a new assistant can locate the current task and actual checks from files alone. Preserve the original project state during the drill.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/55.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 55` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Prepare the release candidate](56-release-candidate.md).
