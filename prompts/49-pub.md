# 49 · Support Flutter and Dart

08 · Additional ecosystems

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 49` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Support .NET NuGet](48-nuget.md). Read its receipt for residual risks.

**Where to work** — crates/parsers/pub, fixtures/pub, docs/SUPPORT.md, desktop and CLI registration. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-parse](../.agents/skills/radar-parse/SKILL.md)
- [radar-advisory](../.agents/skills/radar-advisory/SKILL.md)
- [radar-verify](../.agents/skills/radar-verify/SKILL.md)

## Implementation

1. Add a bounded data-only reader for pubspec.lock and pubspec.yaml. Check current format documentation and document precisely supported versions. Integrate discovery, source spans, normalized identity, consent, coverage and selection in desktop, CLI and editor.
2. Keep hosted, SDK, git and path packages separate. Distinguish direct main, direct dev and transitive entries. When the lock lists versions but lacks edges, display a flat inventory and support an optional trusted exported dependency graph.
3. Use a verified ecosystem-specific comparator and OSV key. For incomplete resolution show the available inventory and explain what evidence is missing. Update the public support matrix and user-facing error messages.

## Acceptance evidence

- [ ] Test direct development scope, a custom host, Flutter SDK and ambiguous transitive relationships. Do not fabricate a path to a transitive entry.
- [ ] Run the shared adapter conformance suite, a malformed sample and a mixed npm plus Flutter and Dart project. Confirm one parser failure does not erase another parser’s results.

## Close this step

Edit `context/progress/49.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 49` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Build an offline advisory index](50-offline-index.md).
