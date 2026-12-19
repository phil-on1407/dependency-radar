# Dependency Radar · Start here

**One project folder for Codex, Antigravity and Claude Code.** This kit contains the English build plan, project rules, test inputs, UI references and handoff tooling. It does not contain the finished scanner. The first usable offline demonstration is step 07.

## First session

1. Extract the entire folder, including `.agents` and `.claude`. Open the folder containing this file as the project root. Keep the kit in the root as you build. Start in a fresh folder or merge carefully into an existing project. Do not overwrite an active project's instructions or receipts.
2. Paste the prompt below in any of the three tools. The two commands use only Node.js built-ins. Node 20+ is a convenient baseline. The agent can also follow the Markdown-only procedure in [Workflow](docs/WORKFLOW.md).
3. Review the resulting changes and checks. To change tools, open the same working tree and use the same prompt. A different computer or remote agent needs the latest project files and receipts, including uncommitted work you intentionally transfer.

```text
Read AGENTS.md and START-HERE.md in this project root. Run node tools/flow.mjs check and node tools/flow.mjs next. Read context/DECISIONS.md, the current and previous receipts, the selected prompt and its listed skills. Reconcile them with the actual files. Resume the active task or implement the next unfinished task end to end. Verify it, update its receipt, then stop with a concise handoff. Keep the product and all project artifacts in English. Do not publish anything.
```

## Choose a useful stopping point

| End at | What you can inspect |
|---|---|
| 07 | Four deterministic scenarios in a desktop demo and CLI |
| 17 | Actual repository scanning, offline cache, consent and public vulnerability lookups |
| 27 | Desktop experience, risk, upgrades, comparison, review, monitoring, reports and credits |
| 31 | Desktop and CLI beta readiness review for macOS, Windows and Ubuntu |
| 36 | Optional AI providers and seven evidence-based actions |
| 39 | VS Code and Cursor extension bundles and compatibility checks |
| 49 | RubyGems, pnpm, Yarn, PHP, Python, Rust, Go, JVM, .NET and Dart |
| 56 | Offline index, SBOM, usage evidence, CI, portfolio and final release decision |

For longer runs use [Run through a milestone](playbooks/RUN-THROUGH.md) or [Build all 56 steps](playbooks/BUILD-ALL.md). For a deliberate pause or recovery use [Handoff](playbooks/HANDOFF.md). To inspect a change without marking it done use [Review](playbooks/REVIEW.md).

## Find the right file

- [56 ordered implementation prompts](prompts/INDEX.md) · [Product](docs/PRODUCT.md) · [Architecture and contracts](docs/CONTRACTS.md)
- [UI specification](docs/design/UI.md) · [Visual review](docs/design/REVIEW.md) · [Example cases](docs/CASES.md)
- [Project workflow](docs/WORKFLOW.md) · [Shared skills](docs/SKILLS.md) · [Privacy](docs/PRIVACY.md) · [AI](docs/AI.md)
- [Delivery matrix](docs/RELEASE-MATRIX.md) · [Reference documentation](docs/SOURCES.md)

The project name is provisional. Keep the credits [Phil On](https://philon.net) and [Support on Ko-fi](https://ko-fi.com/philon1988) intact.
