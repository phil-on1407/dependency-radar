---
name: radar-resume
description: "Resume a numbered Dependency Radar task or hand it to another coding assistant. Use at session boundaries, interruptions and tool changes."
---

# Resume

Work from the project root. Follow AGENTS.md and the active numbered prompt.

1. Read context/DECISIONS.md, run node tools/flow.mjs next and inspect the indicated receipt and most recent completed receipt. Treat the current tree and actual test results as evidence.
2. Check the working tree and active branch if present. Identify changes that predate this task. Compare the handoff with files on disk. Re-run a focused check when stale. Never reset someone else’s work.
3. Run node tools/flow.mjs begin NN for the selected ID. Read its prompt and named skills. Before a long operation, update the active receipt with paths, a concrete next action and relevant constraints.
4. At pause, keep the receipt active. Add what passed, what failed and the first command or file to revisit. Reserve blocked for a concrete dependency. At completion run finish only with real evidence.
5. For a different checkout transfer the same work and context together. Resolve conflicting receipts manually against the implementation. Keep one writer per branch.

## Evidence to leave

Leave one coherent receipt under context/progress. Include the exact next check and any unverified host. Exclude tokens, client names, absolute paths and raw logs.
