# Tool-independent workflow

The working tree carries context. Automatic rule discovery is a convenience. For a new or restricted tool, paste the English prompt in START-HERE.md and explicitly attach the listed files if the tool lacks workspace access.

| Assistant | Starting instructions | Project skills |
|---|---|---|
| Codex | AGENTS.md | .agents/skills |
| Antigravity | AGENTS.md with GEMINI.md as a short entry | .agents/skills |
| Claude Code | CLAUDE.md imports AGENTS.md | .claude/skills, mirrored from .agents/skills |

Use the same workspace root. In an existing checkout preserve unrelated instructions and review conflicts deliberately. Hidden folders must travel with the work. A separate checkout needs the same source revision and current progress. Remote sessions cannot see unsaved local work. Do not share credentials or rely on chat history.

## Lifecycle

| Command from root | Effect |
|---|---|
| `node tools/flow.mjs check` | Check prompt manifest, skill mirrors, order and receipt structure. No external calls. |
| `node tools/flow.mjs next` | Read the current or next task, last summary, gaps and resume details. |
| `node tools/flow.mjs begin 01` | Create context/progress/01.json if missing. Repeating the current step preserves notes. |
| `node tools/flow.mjs finish 01` | Require a summary, changed paths, check evidence, next action and no blocker. Mark the receipt done. |
| `node tools/flow.mjs sync-skills --write` | Regenerate managed Claude copies after reviewing differences. |
| `node tools/test-flow.mjs` | Exercise the workflow using disposable copies. Real project progress stays unchanged. |

Use two digits. Before a lengthy action, fill in the current file, decisions made and exact next action. A check entry is a string with the command or manual action, observed outcome and environment. Track pending platform/signing checks in gaps and docs/RELEASE-MATRIX.md. An engineering step can be complete when its documented implementation and executable acceptance checks pass and required external verification is explicitly outstanding. Do not present that as a release pass. An unimplemented requirement or failed applicable check keeps the task active.

## Markdown and JSON fallback

Read prompts/INDEX.md in order. Use the first step without a done receipt. If there is an active or blocked receipt, reconcile it first. Read the task and referenced skills. Create context/progress/NN.json using the structure below, replacing the ID. Fill the arrays with plain English strings, not nested objects.

```json
{
  "id": "01",
  "status": "active",
  "summary": "",
  "changed": [],
  "checks": [],
  "gaps": [],
  "next": "",
  "blocker": ""
}
```

Allowed states are active, blocked and done. A blocked step needs a specific blocker and a recovery action. Clear the blocker and return to active once resolved. Set done manually only after the same evidence checks as the helper. The helper checks form, not truth. Re-run the product checks named in the receipt after a handoff if the tree or environment has changed.

## Recovery

- Interrupted in a step? Reopen the same folder, run next, inspect actual changes and continue. Never rerun a destructive scaffold on top of existing work.
- Conflicting receipts? Compare both branches with tests and reconcile the same task before advancing. Preserve both records outside the numbered sequence until resolved. Do not skip gaps.
- Regression found after completion? Keep the historical record. Add the fix and failing regression test to the current step and refer back to the earlier receipt. After the sequence ends add a numbered follow-up, plan entry and index link as needed.
- Keep instructions, canonical skills, mirrors, decisions, receipts, prompts and app changes together when saving a revision. Exclude personal config, build output, raw scans, user secrets and local screenshots containing private data. No mandatory cloud service, MCP server, assistant subscription or auto-executing hook is used by the kit.
