# 25 · Export portable JSON and Markdown

04 · Desktop workflows and upgrade verification

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 25` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Add local risk review decisions](24-review-decisions.md). Read its receipt for residual risks.

**Where to work** — crates/core/report, crates/cli, apps/desktop. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-contracts](../.agents/skills/radar-contracts/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)

## Implementation

1. Create an export preview for selected scope, findings, unknowns, change history, source freshness, recommended actions and exception policy. Include the schema version and methodology.
2. Provide default-redacted Markdown and JSON. Escape hostile labels, URLs, code fences and table cells. Use relative file references only when approved. Make omissions clear.
3. Write to an explicit destination outside the scanned target by default. Handle collision confirmation, cancellation, denied folders and atomic replacement.

## Acceptance evidence

- [ ] Test long package names, pipes, markup, embedded tokens and denied output. Compare exported counts with the selected scope.
- [ ] Assert no keys, absolute roots, private project data or raw payloads leak in default reports. Round-trip JSON and inspect rendered Markdown.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/25.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 25` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Watch open projects and new advisories](26-monitor.md).
