# 30 · Package desktop and CLI beta builds

05 · Desktop beta readiness

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 30` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Harden the scanner and measure performance](29-hardening.md). Read its receipt for residual risks.

**Where to work** — apps/desktop/src-tauri, crates/cli, .github/workflows, docs/DELIVERY.md. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-desktop](../.agents/skills/radar-desktop/SKILL.md)
- [radar-release](../.agents/skills/radar-release/SKILL.md)
- [radar-verify](../.agents/skills/radar-verify/SKILL.md)

## Implementation

1. Prepare build jobs for macOS Intel and Apple Silicon DMG, Windows x64 NSIS and MSI, Ubuntu x64 deb and AppImage, and matching CLI archives. Document prerequisites and supported OS versions by observed evidence.
2. Pin dependencies and actions, separate signing from untrusted CI, generate checksums, list required OS runtimes and validate installed resources. Keep release publication disabled.
3. Write install, update, uninstall, self-build, smoke test and rollback steps. Use docs/RELEASE-MATRIX.md for actual results and any missing signing credentials.

## Acceptance evidence

- [ ] Run available native build and clean-profile checks. For other hosts create explicit matrix jobs and mark pending until they return.
- [ ] Confirm packages exclude context, keys, scan history and unrelated tools. Verify displayed version and Credits in a build.

## Close this step

Edit `context/progress/30.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 30` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Evaluate the no-account beta](31-beta-gate.md).
