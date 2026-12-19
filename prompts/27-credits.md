# 27 · Finish settings, privacy and Credits

04 · Desktop workflows and upgrade verification

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 27` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Watch open projects and new advisories](26-monitor.md). Read its receipt for residual risks.

**Where to work** — apps/desktop, packages/ui, product metadata, README.md. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Centralize the creator name Phil On and the exact links https://philon.net and https://ko-fi.com/philon1988. Implement About & Credits with version, contributors, licenses, sources and a voluntary Support on Ko-fi button.
2. Open links only on an intentional user action in the system browser, with no embedded trackers. Add matching links to README. Use the same metadata in future extension code.
3. Finish theme, update schedule, per-source permissions, retention, cache clearing, remove project and settings reset with precise copy for their effects.

## Acceptance evidence

- [ ] Check offline launch sends no link request. With a mocked opener assert the exact destination of each click and denial of other schemes.
- [ ] Verify credits remain accessible with no project or AI. Check reset and deletion behavior on two independent projects.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/27.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 27` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Run usability and accessibility review](28-usability.md).
