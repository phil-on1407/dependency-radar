# 19 · Build the dependency explorer

04 · Desktop workflows and upgrade verification

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 19` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Create Projects and Overview](18-projects.md). Read its receipt for residual risks.

**Where to work** — apps/desktop, packages/ui/tree, crates/core. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)
- [radar-parse](../.agents/skills/radar-parse/SKILL.md)

## Implementation

1. Connect the live tree to stable path IDs. Virtualize visible rows and lazily expand children with scopes and direct or transitive labels. Keep the current workspace visible.
2. Support incremental search by package, version, alias and advisory. Reveal ancestors of a match and restore expansion after clearing. Expose native accessible tree semantics or an equivalent hierarchical list.
3. Provide one keyboard route to the evidence inspector and open validated file locations. For huge graphs return bounded views and an explicit lower bound.

## Acceptance evidence

- [ ] Use a large synthetic graph with long scoped names, two copies, a shared node and a cycle. Check scroll stability and bounded expansion.
- [ ] Navigate using arrows, Enter, Escape and search. Verify focus and selected path survive filter changes and rescan.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/19.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 19` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Add a focused dependency graph](20-why-installed.md).
