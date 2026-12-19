# 07 · Deliver the first end-to-end demo

01 · Foundation and first working example

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 07` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Build the design system and window shell](06-design-foundation.md). Read its receipt for residual risks.

**Where to work** — apps/desktop, crates/core, packages/ui. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-desktop](../.agents/skills/radar-desktop/SKILL.md)
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)
- [radar-compare](../.agents/skills/radar-compare/SKILL.md)

## Implementation

1. Add an explicit Open sample entry. Bind the desktop to the same Rust demo results as the CLI. Show the sample label persistently and keep the demo outside real project history.
2. Build path selection, remaining-path inspector and a snapshot picker using the reference compositions. Start at B. Support A, B, C and D and retain selection by stable identity.
3. Make the incomplete case actionable. Show which lookup is missing and prevent a verified-fix label. Add a short offline walkthrough.

## Acceptance evidence

- [ ] Walk from B to report-builder and then to C using the keyboard. Return to D and verify no false resolution.
- [ ] Diff CLI and desktop normalized results. Render and inspect both themes with no API keys.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/07.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 07` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Bound repository discovery](08-discovery.md).
