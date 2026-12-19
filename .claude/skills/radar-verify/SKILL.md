---
name: radar-verify
description: "Plan regression tests, compare golden fixtures, check performance or conduct an independent acceptance pass."
---

# Verify

Work from the project root. Follow AGENTS.md and the active numbered prompt.

1. Write the failing case first. Pin time, scanner mode and source data. Keep test data synthetic and deterministic. Assert user outcomes and detailed coverage, not only snapshots of markup.
2. Run changed unit tests, related integration checks, type/lint checks and relevant UI journeys. Use contracts in docs/CASES.md. Separate the toolkit self-check from product tests.
3. Report host, commands, results, known skips and failing assertions. Benchmark with dataset, hardware and repetitions. Do not weaken expected outcomes to make a test green.
4. Review the diff for unrelated changes and secrets. For native targets without a local runtime add an explicit CI/manual row, never an inferred pass.

## Evidence to leave

Attach commands and concise results to the active receipt. Use a reproducible fixture for each defect and document outstanding platform proof.
