# AI integration

AI is an optional user-initiated explanation of evidence already collected. Keep public vulnerability matching deterministic. Provide seven English actions described in step 36. Distinguish public advisory evidence, local observation, a recommended test and a hypothesis. The user pays their provider directly when applicable.

## Contract

Input fields may include action, public package, ecosystem, exact version, evidence IDs, approved short advisory details, patch evidence, abstract scope and known unknowns. Let users preview the destination and exact payload. Never include project names, source files, private package names, absolute paths or secrets. Make all context strings untrusted. Never send credentials as model input.

Require structured output fields summary, evidenceIds, conditions, uncertainties, suggestedChanges, regressionChecks and sources. Validate claims against supplied data. Reject ungrounded advisory IDs and versions. Keep cited sources within the approved set. If code usage or release notes are missing, state exactly what cannot be assessed. Discard unauthorized output actions. A generated coding prompt or issue is a local draft for the human to review.

## Editor risk explanation

The editor can request Explain Risk for a confirmed public package from its current trusted OSV scan. Seven fixed provider profiles are available, excluding custom origins. The editor stores optional cloud keys separately in VS Code SecretStorage. The bundled CLI reconstructs evidence locally. The user reviews the provider destination, model and redacted payload before the key is read. A changed preview blocks the request. The secret goes only to the trusted CLI over stdin and never through a command argument or workspace file. Local inference uses no cloud credential. No hosted generation or real key operation was part of the build 8 tests.

## Provider support

- OpenAI Responses, Anthropic Messages and Gemini each have a dedicated serializer and response parser.
- DeepSeek, OpenRouter and custom OpenAI-compatible profiles use tested protocol subsets. Keep capability and model selection per profile.
- Ollama and LM Studio may use an explicitly configured local endpoint. Plain HTTP is restricted to verified loopback. Do not auto-discover local servers, reuse cloud keys locally or silently switch to hosted inference.

Use platform secret storage or an explicit in-memory session. Never log credentials, persist raw requests, send keys through process arguments or allow a workspace to set the provider host. Do not follow credential-bearing redirects. Connection tests must be explicit. Mock transports are the default for CI. Keep actual paid requests out of automated acceptance. Track status for each provider independently.

## Implemented boundary (`crates/ai`, Step 32)

- `ProviderRegistry` initializes all 8 provider presets **disabled** by default with zero network calls on startup.
- `SecretStore` trait enforces origin-bound credential lookup (`normalize_origin`): changing a profile's endpoint origin immediately blocks reuse of the old key (`AiError::OriginMismatch`).
- `SessionSecretStore` stores keys in process memory wrapped in `zeroize::Zeroizing`, wiped on delete/replace/drop. The desktop exposes explicit save, load and delete operations through `keyring`. No vault access occurs on startup. One entry per provider includes the normalized origin. A mismatched origin cannot load a credential. Session settings and model IDs are not automatically persisted. Only the in-memory mock was exercised for OS storage. `SimulatedVaultStore` covers locked and unavailable vault states in CI.
- `build_redacted_preview` strips secrets (`sk-*`, `AIza*`, `ghp_*`, `Bearer *`), absolute host paths, private package names, and non-HTTPS sources prior to user review.
- `UreqAiTransport` sets `redirects(0)` and explicit timeouts so credential-bearing redirects are blocked.
- Tauri commands (`list_ai_profiles`, `save_ai_profile`, `set_ai_secret`, `delete_ai_secret`, `test_ai_connection`) expose `AiProfileSummary` only — never raw API keys.

## Provider Capability Table (Step 35)

| Preset | Protocol | Key Required | Loopback HTTP | Structured Output | Usage Accounting |
| --- | --- | --- | --- | --- | --- |
| OpenAI Responses | `/v1/responses` | Yes (`Authorization: Bearer`) | No (HTTPS only) | Yes | Yes |
| Anthropic Messages | `/v1/messages` | Yes (`x-api-key`) | No (HTTPS only) | Yes | Yes |
| DeepSeek | `/v1/chat/completions` | Yes (`Authorization: Bearer`) | No (HTTPS only) | No | Yes |
| OpenRouter | `/v1/chat/completions` | Yes (`Authorization: Bearer`) | No (HTTPS only) | Yes | Yes |
| OpenAI-Compatible | `/v1/chat/completions` | Yes (`Authorization: Bearer`) | No (HTTPS only) | No (conservative default) | No |
| Google Gemini | `/v1beta/models/{m}:generateContent` | Yes (`x-goog-api-key` header) | No (HTTPS only) | Yes | Yes |
| Ollama | Loopback `/v1/chat/completions` | No (cloud keys blocked) | Yes (`127.0.0.1` / `::1` / `localhost` only) | No | No |
| LM Studio | Loopback `/v1/chat/completions` | No (cloud keys blocked) | Yes (`127.0.0.1` / `::1` / `localhost` only) | No | No |

Strictly offline scans perform **zero** requests (even to loopback). Local inference runs **only** on explicit user action with zero port probing and zero silent fallback to hosted providers.

## Upgrade explanation

Review fixes exposes the assistant on the checked release line. The Rust bridge reconstructs the package and exact version, validates the current recheck, and includes the relevant public advisory IDs, aggregate parent compatibility and major-change flag. Only a clean recheck with compatible parent evidence supplies a proposed version. An affected or blocked target produces a blocker explanation with no replacement version. A missing, expired or unavailable recheck prevents the upgrade action. Other actions remain available without an upgrade suggestion. A changed preview is rejected before sending. The validator checks version tokens and advisory IDs in the summary, conditions, uncertainties, changes and regression checks. Generated text remains a hypothesis.
