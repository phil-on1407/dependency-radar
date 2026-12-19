# 35 · Add Gemini and local inference profiles

06 · Optional AI with user-owned keys

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 35` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Support DeepSeek, OpenRouter and compatible endpoints](34-ai-compatible.md). Read its receipt for residual risks.

**Where to work** — crates/ai/providers, apps/desktop/settings, fixtures/ai. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-providers](../.agents/skills/radar-providers/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Implement a Gemini adapter after checking current official request and response schemas. Isolate auth style, safety stops, usage and model availability.
2. Add user-selected Ollama and LM Studio local profiles through verified compatible endpoints. Allow plain HTTP only for explicit loopback targets. Keep cloud tokens out of local requests.
3. Expose a per-profile capability table. Distinguish strictly offline scans from explicitly initiated local inference. Never probe the network for model servers automatically.

## Acceptance evidence

- [ ] Test malformed responses, denied models, local server unavailable and no-key loopback use with mock transports.
- [ ] Verify no implicit fallback to a hosted model and no traffic until user action. Document unsupported options per preset.

## Close this step

Edit `context/progress/35.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 35` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Deliver grounded AI actions](36-ai-actions.md).
