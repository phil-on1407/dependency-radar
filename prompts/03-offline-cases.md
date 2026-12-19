# 03 · Load the four offline scenarios

01 · Foundation and first working example

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 03` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Define the scan protocol](02-scan-protocol.md). Read its receipt for residual risks.

**Where to work** — examples/scan-cases, crates/core, crates/advisory, test support. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-advisory](../.agents/skills/radar-advisory/SKILL.md)
- [radar-compare](../.agents/skills/radar-compare/SKILL.md)

## Implementation

1. Inspect the supplied JSON specimens. Build a fixture-only reader for the four input directories and the single advisory. Keep expected.json strictly on the assertion side.
2. Implement an injectable lookup interface and a deterministic fixture transport. Limit fixture results to the explicit demo mode. Make D retry a single unresolved tuple while leaving A, B and C deterministic.
3. Add a fixture identity signpost and a source date placeholder that cannot appear as current live evidence.

## Acceptance evidence

- [ ] Assert A has two affected paths, B one, C zero and D incomplete according to docs/CASES.md once resolved. At this stage test the lookup keys directly.
- [ ] Reject using sample answers for an arbitrary repository. Run without network, credentials or dependency installation in fixtures.

## Close this step

Edit `context/progress/03.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 03` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Read npm v3 and preserve physical copies](04-npm-v3.md).
