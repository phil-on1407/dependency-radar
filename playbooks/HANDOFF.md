# Switch assistants

## Before leaving the old tool

```text
Pause safely. Inspect the working tree, reconcile the active step and save the precise checkpoint in context/progress. Record what changed, exact checks and outcomes, what failed, risks, gaps, and the first file or command the next agent should use. Update context/DECISIONS.md for durable choices. Never mark unfinished work done. Run node tools/flow.mjs check and node tools/flow.mjs next. Do not include secrets, commit, push or erase work.
```

## In the new tool

```text
Read the root AGENTS.md and docs/WORKFLOW.md. Use node tools/flow.mjs next and compare its output with context/DECISIONS.md, the latest receipts and the current working tree. Load the indicated prompt and skills. Reproduce the last focused check where feasible. Resume from the actual checkpoint, preserve existing work and complete just this task. Report verified outcomes and any remaining platform checks, then save the receipt.
```
