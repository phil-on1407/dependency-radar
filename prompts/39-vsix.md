# 39 · Package and check VSIX distributions

07 · VS Code and Cursor

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 39` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Create editor views and commands](38-editor-views.md). Read its receipt for residual risks.

**Where to work** — apps/vscode, .github/workflows, docs/RELEASE-MATRIX.md. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-editor](../.agents/skills/radar-editor/SKILL.md)
- [radar-release](../.agents/skills/radar-release/SKILL.md)
- [radar-verify](../.agents/skills/radar-verify/SKILL.md)

## Implementation

1. Bundle matching CLI artifacts into platform-specific VSIX files. Preserve executable permissions where required and exclude toolkits, private data, keys and test fixtures beyond the explicit demo.
2. Document manual VSIX installation, supported editor versions, uninstall and upgrade. Test VS Code and Cursor separately with the desktop closed. Record local-only support and remote exclusions.
3. Prepare marketplace metadata and an offline compatibility matrix without submitting. Show a useful recovery message for unsupported architecture or protocol.

## Acceptance evidence

- [ ] Inspect each available VSIX manifest and file inventory. Run a clean editor-profile smoke test including the credits links.
- [ ] Record unavailable editor or OS tests as pending and check no runtime download or project-supplied executable is required.

## Close this step

Edit `context/progress/39.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 39` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Support RubyGems and Rails](40-ruby.md).
