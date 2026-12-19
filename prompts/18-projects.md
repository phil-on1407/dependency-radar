# 18 · Create Projects and Overview

04 · Desktop workflows and upgrade verification

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 18` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Complete the real CLI and source status](17-production-cli.md). Read its receipt for residual risks.

**Where to work** — apps/desktop, packages/ui, crates/storage. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)
- [radar-desktop](../.agents/skills/radar-desktop/SKILL.md)

## Implementation

1. Design a quiet first launch with Open project and Try sample. Add a recent-project list, relocation of a missing root with revalidation, removal and an explicit scan-mode picker.
2. Build an overview centered on what needs attention, coverage, freshness and the last successful scan. Allow drill-down into unresolved identities, excluded packages and specific findings.
3. Persist filters per project, reset stale selection after a project switch and keep navigation responsive while a scan runs.

## Acceptance evidence

- [ ] Test first use offline, a previously opened project, a vanished root, cancel and switching during a scan.
- [ ] Ensure zero findings with 0% coverage cannot look like a clean scan. Verify all actions using the keyboard.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/18.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 18` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Build the dependency explorer](19-dependency-tree.md).
