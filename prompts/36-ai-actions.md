# 36 · Deliver grounded AI actions

06 · Optional AI with user-owned keys

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 36` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Add Gemini and local inference profiles](35-ai-more.md). Read its receipt for residual risks.

**Where to work** — crates/ai, apps/desktop/inspector, docs/AI.md. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-providers](../.agents/skills/radar-providers/SKILL.md)
- [radar-compare](../.agents/skills/radar-compare/SKILL.md)
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)

## Implementation

1. Add Explain risk, Assess project impact, Suggest upgrade, Review breaking changes, Create regression checklist, Draft coding prompt and Draft issue. Use English throughout.
2. Generate a minimal preview per action. Permit an optional approved public-advisory refresh through the existing lookup service. Validate evidence IDs, package identity and version claims. Clearly label hypotheses and missing release-note evidence.
3. Render safe structured results with copy, retry and cancel. Keep drafts local and remove any direct send, command execution or automatic issue creation.

## Acceptance evidence

- [ ] Test an invented CVE, a fabricated fix version, hostile text, unknown reachability and a provider outage. A model cannot change scanner state.
- [ ] Verify all seven actions with a fake provider. Check deletion, re-generation after changed evidence and no exposure of private names.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/36.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 36` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Build the editor transport](37-editor-bridge.md).
