---
name: radar-providers
description: "Build or test optional user-key AI adapters, provider selection and evidence-grounded assistant actions."
---

# Providers

Work from the project root. Follow AGENTS.md and the active numbered prompt.

1. Read docs/AI.md. Implement one adapter per wire protocol and capability tests per preset. Verify the current official API before choosing fields. Keep model and provider explicit.
2. Prepare a minimal structured evidence envelope. Allow preview and cancellation before sending. Resolve secrets only in the trusted process. Do not send source, private package names or absolute paths.
3. Treat output as untrusted. Validate a typed response, check all references and patch version claims against the evidence and show limitations. Do not allow shell actions, autonomous tool use or database edits.
4. Use mock transports for auth, rate limit, timeout, cancellation, malformed output and invented IDs. Never require a live credential for tests. Reproduce provider failure with the deterministic view intact.

## Evidence to leave

Record adapter, supported protocols, fixture tests, payload fields and any optional live probe separately. Never include API keys in a receipt.
