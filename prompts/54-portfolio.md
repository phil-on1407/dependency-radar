# 54 · Build the multi-project dashboard

09 · Offline use, automation and portfolio

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 54` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Export SARIF and enforce a CI policy](53-ci.md). Read its receipt for residual risks.

**Where to work** — crates/storage, crates/core, apps/desktop/portfolio. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)
- [radar-advisory](../.agents/skills/radar-advisory/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Aggregate latest valid per-project snapshots with visible pending, stale and failed overlays. Present one compact row per project, open advisories, KEV, unchecked count, last scan and next action.
2. Allow cross-project search by package or advisory. Separate distinct advisories from affected projects and paths. Drill into the exact project, workspace, version and parent chain.
3. Queue bounded refreshes for approved sources per project, support cancellation and redacted export. Respect remembered consent independently across roots.

## Acceptance evidence

- [ ] Test three synthetic projects with one shared CVE, one offline project and another with a partial latest scan. Ensure counts are clearly defined.
- [ ] Verify removal, expiry, permission revocation and search never mix local data or disclose one project to another provider.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/54.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 54` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Check feature parity and handoff recovery](55-parity.md).
