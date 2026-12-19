# 38 · Create editor views and commands

07 · VS Code and Cursor

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 38` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Build the editor transport](37-editor-bridge.md). Read its receipt for residual risks.

**Where to work** — apps/vscode, packages/ui, packages/contracts. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-editor](../.agents/skills/radar-editor/SKILL.md)
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Implement Scan Workspace, Why Installed?, Open Finding, Compare Scans and Open Credits. Use a TreeView, source-linked diagnostics and a compact inspector with accurate unknown states.
2. Provide trusted local navigation, consent before lookup and explicit configuration of optional assistance via editor SecretStorage. Share the evidence schema and preview rules. Never forward keys through untrusted content.
3. Make theme, keyboard access, HTML isolation, root switch, cancel and stale-diagnostic cleanup reliable. Use creator and Ko-fi links from product metadata.

## Acceptance evidence

- [ ] Check scan, locate, review, compare, remove diagnostics, deny trust, cancel and credits. Verify hostile strings remain text.
- [ ] Compare A/B/C/D and an observed drift record with desktop/CLI results and inspect a 360-pixel sidebar.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/38.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 38` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Package and check VSIX distributions](39-vsix.md).
