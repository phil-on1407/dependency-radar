# 45 · Support Cargo

08 · Additional ecosystems

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 45` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Support Python with uv and Poetry](44-python.md). Read its receipt for residual risks.

**Where to work** — crates/parsers/cargo, fixtures/cargo, docs/SUPPORT.md, desktop and CLI registration. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-parse](../.agents/skills/radar-parse/SKILL.md)
- [radar-advisory](../.agents/skills/radar-advisory/SKILL.md)
- [radar-verify](../.agents/skills/radar-verify/SKILL.md)

## Implementation

1. Add a bounded data-only reader for Cargo.lock and Cargo.toml. Check current format documentation and document precisely supported versions. Integrate discovery, source spans, normalized identity, consent, coverage and selection in desktop, CLI and editor.
2. Map verified public registry sources to crates.io. Resolve package references by name, version and source. Keep workspace roots and conditional dependencies distinct. Do not infer feature activation from a lock alone.
3. Use a verified ecosystem-specific comparator and OSV key. For incomplete resolution show the available inventory and explain what evidence is missing. Update the public support matrix and user-facing error messages.

## Acceptance evidence

- [ ] Test two crate versions, a git revision, a path dependency and a target-specific dependency with uncertain activation.
- [ ] Run the shared adapter conformance suite, a malformed sample and a mixed npm plus Cargo project. Confirm one parser failure does not erase another parser’s results.

## Close this step

Edit `context/progress/45.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 45` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Support Go modules](46-go.md).
