# 01 · Bootstrap the shared workspace

01 · Foundation and first working example

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 01` before editing. If already active, continue from the recorded checkpoint.

Start in the extracted kit root. Inspect existing files before scaffolding. Run `node tools/flow.mjs check` first.

**Where to work** — Cargo.toml, crates/core, crates/cli, apps/desktop, packages, docs/BUILD.md. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-contracts](../.agents/skills/radar-contracts/SKILL.md)
- [radar-desktop](../.agents/skills/radar-desktop/SKILL.md)

## Implementation

1. Inspect the extracted project before scaffolding. Keep the prompt kit, hidden skills and context files intact. Use the provisional package namespace philon-radar and make display identity configurable.
2. Create a Rust workspace, minimal CLI, Tauri 2 desktop with React, TypeScript strict and Vite, and a JS workspace with one pinned package manager. Set the native window title and render a real version from a restricted Rust command.
3. Pin compatible toolchains, generate lockfiles, document clean prerequisites for macOS, Windows and Ubuntu, and add root lint, typecheck, test and build scripts. Create a platform smoke CI matrix without publication.

## Acceptance evidence

- [ ] Run the CLI version and a Rust unit test. Build the web assets and exercise the version bridge in an available host or test harness.
- [ ] Check a clean development checkout can locate every documented command. Record untested native hosts and setup failures explicitly.

## Close this step

Edit `context/progress/01.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 01` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Define the scan protocol](02-scan-protocol.md).
