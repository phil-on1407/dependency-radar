# 02 · Define the scan protocol

01 · Foundation and first working example

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 02` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Bootstrap the shared workspace](01-workspace.md). Read its receipt for residual risks.

**Where to work** — crates/core, packages/contracts, examples. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-contracts](../.agents/skills/radar-contracts/SKILL.md)
- [radar-verify](../.agents/skills/radar-verify/SKILL.md)

## Implementation

1. Translate docs/CONTRACTS.md into typed Rust models and versioned JSON Schema. Make both unavailable and unknown values representable without null-to-zero defaults.
2. Generate or verify TypeScript bindings. Define progress events, diagnostics, scope, source status, relative source locations and completeness. Keep data portable and ordered.
3. Serialize one full scan and one incomplete scan through both languages. Publish the command to regenerate bindings and a drift check.

## Acceptance evidence

- [ ] Round-trip the two reports and compare normalized JSON including unknown or optional fields.
- [ ] Reject an unsupported major and an invalid path without a crash. Prove severity and lookup failure stay distinct.

## Close this step

Edit `context/progress/02.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 02` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Load the four offline scenarios](03-offline-cases.md).
