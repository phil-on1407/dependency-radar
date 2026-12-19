# 20 · Add a focused dependency graph

04 · Desktop workflows and upgrade verification

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 20` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Build the dependency explorer](19-dependency-tree.md). Read its receipt for residual risks.

**Where to work** — apps/desktop, packages/ui/graph, crates/core. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)
- [radar-parse](../.agents/skills/radar-parse/SKILL.md)

## Implementation

1. Implement Why installed? using reverse edges from a selected occurrence. Show the shortest supporting path first, then additional incoming routes and the nearest direct parents.
2. Use a restrained directed layout with React Flow and ELK or a documented equivalent. Compute layout away from the main UI thread, preserve labels, bound large graphs and support reset, zoom and fit.
3. Keep a keyboard-accessible path list with the same selection. Distinguish cycles, shared nodes, optional edges and unknown origins. Return to the prior tree position.

## Acceptance evidence

- [ ] Compare path IDs in tree and graph for nested, shared, cyclic and disconnected packages.
- [ ] Exercise the short-list limit and graph expansion with zoom and reduced motion. Confirm no silent truncation.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/20.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 20` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Build Findings and Risk Inspector](21-risk-inspector.md).
