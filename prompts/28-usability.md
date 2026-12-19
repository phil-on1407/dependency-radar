# 28 · Run usability and accessibility review

05 · Desktop beta readiness

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 28` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Finish settings, privacy and Credits](27-credits.md). Read its receipt for residual risks.

**Where to work** — docs/design, packages/ui, apps/desktop, UI tests. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)
- [radar-verify](../.agents/skills/radar-verify/SKILL.md)

## Implementation

1. Run every task in docs/design/REVIEW.md on real rendered UI. Capture the empty project, B, D, a long tree, graph, diff, consent and Credits. Use a stable test dataset and deterministic timestamps.
2. Check contrast, keyboard navigation, screen-reader descriptions, high scaling, reduced motion, focus restore and narrow layouts. Fix failures in shared components and regression tests.
3. Measure the B-to-remaining-path journey and ask pilot users only when a real pilot is available. Record observed results separately from targets.

## Acceptance evidence

- [ ] Verify screenshots in both themes and the required viewport matrix. Demonstrate the three key journeys without a mouse.
- [ ] Attach evidence of corrections, remaining limitations and manual assistive-technology checks. Do not invent user-test results.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/28.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 28` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Harden the scanner and measure performance](29-hardening.md).
