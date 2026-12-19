# 32 · Create the AI boundary and secret storage

06 · Optional AI with user-owned keys

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 32` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Evaluate the no-account beta](31-beta-gate.md). Read its receipt for residual risks.

**Where to work** — crates/ai, apps/desktop/settings, docs/AI.md. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-providers](../.agents/skills/radar-providers/SKILL.md)
- [radar-desktop](../.agents/skills/radar-desktop/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Introduce a local provider registry, per-provider endpoint and model selection, capability discovery, structured errors, timeout and cancellation. Expose no raw key to the UI after save.
2. Use Keychain, Windows Credential Manager or Linux Secret Service via a maintained crate. Offer session-only storage when unavailable. Add replace, delete and a user-initiated connection test with a clear cost notice.
3. Build a redacted request preview and restrict model endpoints to explicit user settings. Use mocked responses first and keep all deterministic workflows functional without AI.

## Acceptance evidence

- [ ] Exercise a locked vault, wrong key, endpoint switch, credential deletion, cancellation and multiple provider profiles.
- [ ] Check synthetic markers against request destinations, UI errors, process arguments, SQLite, logs and exports. Verify no provider request on startup.

## Close this step

Edit `context/progress/32.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 32` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Add OpenAI and Anthropic adapters](33-ai-native.md).
