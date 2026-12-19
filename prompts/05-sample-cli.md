# 05 · Ship a runnable sample CLI

01 · Foundation and first working example

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 05` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Read npm v3 and preserve physical copies](04-npm-v3.md). Read its receipt for residual risks.

**Where to work** — crates/cli, crates/core, docs/BUILD.md. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-contracts](../.agents/skills/radar-contracts/SKILL.md)
- [radar-compare](../.agents/skills/radar-compare/SKILL.md)

## Implementation

1. Connect the fixture reader, npm parser and findings model. Add a demo subcommand with A, B, C and D selectors and JSON output. Allow no fixture fallback on normal inputs.
2. Implement the first snapshot comparison for the four examples with a shared source identity. Emit machine-readable coverage and remaining paths, plus a human-readable mode.
3. Show exact demo commands in docs/BUILD.md. Write JSON to stdout and diagnostics to stderr.

## Acceptance evidence

- [ ] Use subprocess tests for the A-to-B, B-to-C and B-to-D outcomes. Compare against the supplied expectations.
- [ ] Verify an invalid case fails clearly and redirecting JSON produces a parsable file. Repeat with network disabled.

## Close this step

Edit `context/progress/05.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 05` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Build the design system and window shell](06-design-foundation.md).
