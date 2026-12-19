# 06 · Build the design system and window shell

01 · Foundation and first working example

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 06` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Ship a runnable sample CLI](05-sample-cli.md). Read its receipt for residual risks.

**Where to work** — packages/ui, apps/desktop, docs/design. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)
- [radar-desktop](../.agents/skills/radar-desktop/SKILL.md)

## Implementation

1. Read the design references and tokens. Implement theme variables, platform typography, text/icon buttons, virtual-list row styles, status marks, inputs, skeleton, empty state and focus ring. Add a development-only component gallery.
2. Build the collapsible project rail, toolbar, main panel, inspector and status line. Add native title-bar behavior, correctly sized drag regions if customized, system/light/dark modes and persisted widths.
3. Follow the breakpoints in UI.md. Use only functioning controls. Add a long-label example and English accessibility names.

## Acceptance evidence

- [ ] Inspect light and dark gallery and shell at 1440, 1024 and 800 pixels. Check 200% zoom and keyboard focus order.
- [ ] Confirm content and controls remain available when the inspector becomes a drawer. Record actual captures or missing native verification.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/06.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 06` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Deliver the first end-to-end demo](07-desktop-demo.md).
