# Continue through the whole plan

Use this prompt when you want one assistant to continue across steps without waiting after each one. Repeat it in a new session if needed. Actual session limits, workspace policies, available hosts and permissions still apply.

```text
Work from the project folder containing START-HERE.md. Read AGENTS.md, docs/WORKFLOW.md and context/DECISIONS.md. My goal is the complete open-source dependency scanner specified by all 56 prompts, including desktop and CLI, optional AI, both editors, additional formats, offline data, automation and release validation.

Run node tools/flow.mjs check and node tools/flow.mjs next. Reconcile the current tree and latest receipts. Continue the current task, or begin the first unfinished task. Read its numbered prompt and the exact skills it names, implement and verify it, then persist a concise English receipt with changed paths, real test evidence, gaps and next action. Run the finish and check commands. Re-select the next task from disk after every completion. Repeat through 56 without requesting routine confirmation between tasks. Do not mark work done from plans or mockups alone.

Apply docs/design/UI.md and the PNG references to all applicable views. Test the actual UI and keep the product in English. Respect local-only mode, sensitive data boundaries and user changes. Never publish, tag, push, upload reports, use a real paid credential or run a scanned project's code.

When the session is near its limit or an unavoidable blocker remains, pause safely and write an accurate checkpoint before ending. Do not skip a failed engineering gate. Track platform-only release checks separately from completed engineering. Leave the next assistant a precise first action. At the end, summarize supported surfaces and release blockers using only verified evidence.
```
