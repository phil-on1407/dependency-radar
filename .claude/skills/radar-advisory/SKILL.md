---
name: radar-advisory
description: "Integrate public advisory feeds, affected ranges, aliases, scoring, provenance, coverage or offline updates."
---

# Advisory

Work from the project root. Follow AGENTS.md and the active numbered prompt.

1. Read docs/CONTRACTS.md and docs/PRIVACY.md. Match an exact ecosystem, canonical public name and version. Query only after consent. Preserve a correlation key per input across retries and pagination.
2. Record provider, ID, modified time, retrieval time, validity and original affected evidence. Keep withdrawal history. Never group by title or a related link. Preserve residual active records when one alias is withdrawn.
3. Use the appropriate ecosystem version library. Keep multiple branches, open intervals and explicit version lists. Only a corresponding fixed event supports a patch claim. Separate source severity, KEV evidence and dated EPSS.
4. Test empty responses, malformed batches, stale cache, cancellation and missing pages against a fake server. Unknown is different from zero. Verify that a failure cannot clear an alert.

## Evidence to leave

Leave redacted source fixtures, a deterministic clock, the matched tuples, coverage and a regression for incomplete data.
