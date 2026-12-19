# 04 · Read npm v3 and preserve physical copies

01 · Foundation and first working example

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 04` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Load the four offline scenarios](03-offline-cases.md). Read its receipt for residual risks.

**Where to work** — crates/parsers/npm, crates/core, examples/scan-cases. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-parse](../.agents/skills/radar-parse/SKILL.md)
- [radar-contracts](../.agents/skills/radar-contracts/SKILL.md)

## Implementation

1. Parse the packages map and root manifest of the provided v3 samples. Index physical locations, declared names, exact versions, requested ranges and sources.
2. Resolve nested packages before eligible ancestors. Preserve one hoisted occurrence used by two parents and two independent occurrences with equal identifiers. Store reverse edges and scope per path.
3. Return structured issues for absent dependencies and invalid JSON. Keep this first slice limited to explicitly supported v3 layouts.

## Acceptance evidence

- [ ] Read the supplied files rather than hard-coding package names. Assert the nested copy and the distinct parent path in B.
- [ ] Generate an additional shared-node diamond and a cycle. Traversal must terminate and counts must distinguish paths from copies.

## Close this step

Edit `context/progress/04.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 04` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Ship a runnable sample CLI](05-sample-cli.md).
