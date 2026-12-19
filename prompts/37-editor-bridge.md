# 37 · Build the editor transport

07 · VS Code and Cursor

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 37` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Deliver grounded AI actions](36-ai-actions.md). Read its receipt for residual risks.

**Where to work** — apps/vscode, crates/cli, packages/contracts. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-editor](../.agents/skills/radar-editor/SKILL.md)
- [radar-contracts](../.agents/skills/radar-contracts/SKILL.md)

## Implementation

1. Add a TypeScript extension scaffold with explicit activation, supported engine range and workspace trust policy. Resolve a bundled CLI by platform and architecture without PATH lookup.
2. Implement a version handshake, bounded standard streams, schema checks, cancellation, timeouts, disposal and clear missing-binary errors. Handle multi-root workspaces and root identity.
3. Test against the real CLI where possible and a fake child process for malformed data. Keep extension support independent of the desktop installation.

## Acceptance evidence

- [ ] Test untrusted folders, unsupported targets, ambiguous roots, executable shadowing, truncated output, cancellation and extension disposal.
- [ ] Demonstrate an approved root produces the same normalized report as CLI without secrets on argv.

## Close this step

Edit `context/progress/37.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 37` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Create editor views and commands](38-editor-views.md).
