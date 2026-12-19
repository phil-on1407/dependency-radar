# 08 · Bound repository discovery

02 · Repository scanning and data quality

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 08` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Deliver the first end-to-end demo](07-desktop-demo.md). Read its receipt for residual risks.

**Where to work** — crates/local, crates/cli, apps/desktop. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-scanner](../.agents/skills/radar-scanner/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Accept a user-selected root in a native chooser and an explicit CLI path. Traverse only approved data files with ignore defaults, limits, cancellation and relative display names.
2. Recognize supported and future lockfile types. Surface nested workspaces and independent projects without processing the same file twice. Never read credentials or run project code.
3. Add a discovery preview of found, excluded, unavailable and unsupported files. Keep all actions local.

## Acceptance evidence

- [ ] Test a nested project, a symlink or junction escape, oversized input, denied path and mid-scan cancellation.
- [ ] Use synthetic canaries to prove no file mutations, code execution or network activity.

## Close this step

Edit `context/progress/08.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 08` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Complete npm v2/v3 resolution](09-npm-resolution.md).
