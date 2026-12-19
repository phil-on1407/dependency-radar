# Maintaining project skills

The canonical project skill is a folder at `.agents/skills/radar-name/SKILL.md`. Claude copies are ordinary files to avoid a symlink requirement on Windows. These are project files only. No personal skill installation, editor-specific hooks or configuration changes are required.

1. Capture a procedure when the same hard-won fix, validation pattern or safety rule will help a future session. Keep durable decisions in context/DECISIONS.md and progress in context/progress. Avoid turning one-off notes into skills.
2. Edit the relevant canonical file first. For a new skill use a unique lowercase radar-prefixed directory, matching name and one double-quoted description explaining the trigger. Include the smallest reliable sequence, a failure case and required evidence. Keep it self-contained or link to shared docs by project-root paths.
3. Keep application rules in AGENTS.md. Give the skill a specific trigger. If adding a skill to a prompt, update both the prompt's linked skill list and context/plan.json. Update the index here. Do not change old completion evidence.
4. Compare the managed copies first. Preserve any intentional edits by merging into the canonical file. Run `node tools/flow.mjs sync-skills --write` then `node tools/flow.mjs check`. Only radar-prefixed skill files are managed. Review obsolete copies manually. Keep both paths with the same project revision.
5. Test with a fresh session or a synthetic task. Verify it identifies the right input, applies the intended rule and records test evidence. Never include raw secrets or a private client example.

## Skill index

- [radar-advisory](../.agents/skills/radar-advisory/SKILL.md) — Integrate public advisory feeds, affected ranges, aliases, scoring, provenance, coverage or offline updates.

- [radar-compare](../.agents/skills/radar-compare/SKILL.md) — Work on risk evidence, dependency upgrade planning, snapshot diffs and remediation verification.

- [radar-contracts](../.agents/skills/radar-contracts/SKILL.md) — Change shared Rust models, JSON schemas, event streams, stable identifiers or TypeScript bindings.

- [radar-desktop](../.agents/skills/radar-desktop/SKILL.md) — Work on Tauri commands, native dialogs, SQLite persistence, event delivery or platform-specific integration.

- [radar-editor](../.agents/skills/radar-editor/SKILL.md) — Implement the VS Code and Cursor extension, CLI bridge, diagnostics, tree view or platform-specific VSIX.

- [radar-interface](../.agents/skills/radar-interface/SKILL.md) — Design or review a Dependency Radar desktop screen, filter, table, graph, inspector, dialog or compact editor panel.

- [radar-parse](../.agents/skills/radar-parse/SKILL.md) — Implement a dependency parser or repair resolution of aliases, workspaces, hoisting, platform variants and dependency paths.

- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md) — Review untrusted inputs, outbound destinations, consent, secret storage, saved reports and logs.

- [radar-providers](../.agents/skills/radar-providers/SKILL.md) — Build or test optional user-key AI adapters, provider selection and evidence-grounded assistant actions.

- [radar-release](../.agents/skills/radar-release/SKILL.md) — Prepare reproducible desktop installers, CLI archives, VSIX packages, open-source notices, CI or release readiness.

- [radar-resume](../.agents/skills/radar-resume/SKILL.md) — Resume a numbered Dependency Radar task or hand it to another coding assistant. Use at session boundaries, interruptions and tool changes.

- [radar-scanner](../.agents/skills/radar-scanner/SKILL.md) — Implement read-only project discovery, filesystem boundaries, cancellation, local package checks and Tauri scanner access.

- [radar-verify](../.agents/skills/radar-verify/SKILL.md) — Plan regression tests, compare golden fixtures, check performance or conduct an independent acceptance pass.
