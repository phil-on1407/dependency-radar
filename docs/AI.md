# AI integration

AI is an optional user-initiated explanation of evidence already collected. Keep public vulnerability matching deterministic. Provide seven English actions described in step 36. Distinguish public advisory evidence, local observation, a recommended test and a hypothesis. The user pays their provider directly when applicable.

## Contract

Input fields may include action, public package, ecosystem, exact version, evidence IDs, approved short advisory details, patch evidence, abstract scope and known unknowns. Let users preview the destination and exact payload. Never include project names, source files, private package names, absolute paths or secrets. Make all context strings untrusted. Never send credentials as model input.

Require structured output fields summary, evidenceIds, conditions, uncertainties, suggestedChanges, regressionChecks and sources. Validate claims against supplied data. Reject ungrounded advisory IDs and versions. Keep cited sources within the approved set. If code usage or release notes are missing, state exactly what cannot be assessed. Discard unauthorized output actions. A generated coding prompt or issue is a local draft for the human to review.

## Provider support to build

- OpenAI Responses, Anthropic Messages and Gemini each have a dedicated serializer and response parser.
- DeepSeek, OpenRouter and custom OpenAI-compatible profiles use tested protocol subsets. Keep capability and model selection per profile.
- Ollama and LM Studio may use an explicitly configured local endpoint. Plain HTTP is restricted to verified loopback. Do not auto-discover local servers, reuse cloud keys locally or silently switch to hosted inference.

Use platform secret storage or an explicit in-memory session. Never log credentials, persist raw requests, send keys through process arguments or allow a workspace to set the provider host. Do not follow credential-bearing redirects. Connection tests must be explicit. Mock transports are the default for CI. Keep actual paid requests out of automated acceptance. Track status for each provider independently.
