---
name: radar-contracts
description: "Change shared Rust models, JSON schemas, event streams, stable identifiers or TypeScript bindings."
---

# Contracts

Work from the project root. Follow AGENTS.md and the active numbered prompt.

1. Read docs/CONTRACTS.md. Pick one owner for every field. Document null, missing and unknown separately where meaningful.
2. Keep source order out of persistent identities. Test serialization across OS path separators, duplicate names, unknown enum variants and omitted optional fields.
3. Use versioned schemas and generated or contract-tested TypeScript. Separate stdout JSON from diagnostics. Reject unsupported major versions with an actionable error.
4. Change both producer and consumer fixtures in one diff. Support an earlier compatible reader or add a migration note and a negative test.

## Evidence to leave

Record schema version, compatibility impact, a normalized example and the Rust/TypeScript round-trip checks.
