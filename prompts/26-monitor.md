# 26 · Watch open projects and new advisories

04 · Desktop workflows and upgrade verification

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 26` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Export portable JSON and Markdown](25-report-export.md). Read its receipt for residual risks.

**Where to work** — crates/local, crates/storage, apps/desktop. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-desktop](../.agents/skills/radar-desktop/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)
- [radar-advisory](../.agents/skills/radar-advisory/SKILL.md)

## Implementation

1. Add an opt-in watcher for identified lockfiles. Debounce save storms, detect file replacement and queue one refresh per project with cancellation.
2. Offer optional daily advisory refresh while the app is running, even without file changes. Respect approved public scope, pause offline, check on wake, avoid background AI requests and require review for newly discovered identities.
3. Display actionable changes once, with per-project mute and privacy-preserving OS notifications. Provide an in-app fallback and show the next planned refresh.

## Acceptance evidence

- [ ] Use a fake clock for overnight sleep, repeated saves, revocation, notification denial and changed source data with identical files.
- [ ] Verify local-only mode emits no external requests. Check close or project removal stops its watcher and queue.

## Close this step

Edit `context/progress/26.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 26` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Finish settings, privacy and Credits](27-credits.md).
