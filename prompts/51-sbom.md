# 51 · Add SBOM import and export

09 · Offline use, automation and portfolio

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 51` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Build an offline advisory index](50-offline-index.md). Read its receipt for residual risks.

**Where to work** — crates/parsers/sbom, crates/core/report, apps/desktop, docs/SUPPORT.md. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-parse](../.agents/skills/radar-parse/SKILL.md)
- [radar-contracts](../.agents/skills/radar-contracts/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Implement a documented CycloneDX JSON profile with validated package URLs, reference IDs, dependency relations and provenance. Track artifact identity, scope and generation time separately from source scans.
2. Export a minimized SBOM with parent relationships for supported evidence. Import a supplied build SBOM as a separate inventory and show differences from the relevant lockfile.
3. Keep component presence, source use and runtime execution separate. Treat unknown coordinates as unresolved. Exclude private paths, environment and secrets by default.

## Acceptance evidence

- [ ] Validate a generated document against its pinned official schema and round-trip a shared dependency without losing identity.
- [ ] Test missing graph edges, unknown PURLs, private components, duplicate references and mismatched build identity.

## Close this step

Edit `context/progress/51.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 51` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Add optional local usage evidence](52-usage-evidence.md).
