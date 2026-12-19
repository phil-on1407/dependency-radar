# 52 · Add optional local usage evidence

09 · Offline use, automation and portfolio

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 52` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Add SBOM import and export](51-sbom.md). Read its receipt for residual risks.

**Where to work** — crates/local/usage, crates/core, apps/desktop/inspector. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-scanner](../.agents/skills/radar-scanner/SKILL.md)
- [radar-compare](../.agents/skills/radar-compare/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Provide an explicit local source review for JS/TS inside a selected root. Use a non-executing syntax parser with resource limits. Keep default scans manifest-only. Track import, alias and statically identifiable call references where supported.
2. Link findings to relative source locations and distinguish possible use, unresolved dynamic use, user-confirmed precondition and build artifact presence. Require evidence before using reachable or exposed labels.
3. Keep code excerpts off external transports and default reports. Let the user clear results. Never execute packages or confirm compromise from a static match.

## Acceptance evidence

- [ ] Exercise unused import, indirect alias, dynamic import, unrelated same-name symbol, parse error and a call site in a test-only file.
- [ ] Confirm missing evidence stays unknown. Prove opt-out prevents source reads and no source text escapes.

## Close this step

Edit `context/progress/52.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 52` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Export SARIF and enforce a CI policy](53-ci.md).
