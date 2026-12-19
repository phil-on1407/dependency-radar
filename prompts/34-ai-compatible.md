# 34 · Support DeepSeek, OpenRouter and compatible endpoints

06 · Optional AI with user-owned keys

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 34` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Add OpenAI and Anthropic adapters](33-ai-native.md). Read its receipt for residual risks.

**Where to work** — crates/ai/providers, apps/desktop/settings, fixtures/ai. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-providers](../.agents/skills/radar-providers/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Build a chat-completions adapter with DeepSeek, OpenRouter and user-defined compatible profiles. Keep base URL normalization, auth, supported options and capability checks explicit per provider.
2. Block cross-origin credential reuse, insecure remote transport, provider-controlled redirects and repository overrides. Handle endpoints with and without a trailing version path.
3. Provide connection testing, per-profile model settings and spending controls where supported. Keep provider changes deliberate.

## Acceptance evidence

- [ ] Replay one success and one failure per preset, including a base URL ending in /v1 and an unsupported structured output feature.
- [ ] Prove a redirected or edited destination cannot receive the old key. Unknown cost remains unknown.

## Close this step

Edit `context/progress/34.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 34` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Add Gemini and local inference profiles](35-ai-more.md).
