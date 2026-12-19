# 33 · Add OpenAI and Anthropic adapters

06 · Optional AI with user-owned keys

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 33` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Create the AI boundary and secret storage](32-ai-credentials.md). Read its receipt for residual risks.

**Where to work** — crates/ai/providers, fixtures/ai, apps/desktop/settings. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-providers](../.agents/skills/radar-providers/SKILL.md)
- [radar-contracts](../.agents/skills/radar-contracts/SKILL.md)

## Implementation

1. Verify current official OpenAI Responses and Anthropic Messages references. Implement separate serializers, auth handling, text extraction, usage accounting and stop reasons with model IDs selected by the user.
2. Use one validated internal result type. Enforce separate origin-bound credentials, request size and time limits. Offer model entry if listing is unsupported.
3. Wire both presets into the settings panel and show actionable errors without echoing sensitive provider bodies.

## Acceptance evidence

- [ ] Use independent fixtures for both protocols. Cover success, invalid model, denied credentials, rate limit, no content, truncation and cancellation.
- [ ] Run both through the same redaction and schema tests. Record live use as unverified unless a user separately authorizes a probe.

## Close this step

Edit `context/progress/33.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 33` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Support DeepSeek, OpenRouter and compatible endpoints](34-ai-compatible.md).
