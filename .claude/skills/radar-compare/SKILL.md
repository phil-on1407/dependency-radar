---
name: radar-compare
description: "Work on risk evidence, dependency upgrade planning, snapshot diffs and remediation verification."
---

# Compare

Work from the project root. Follow AGENTS.md and the active numbered prompt.

1. Run the A/B/C/D cases in docs/CASES.md. Separate affected versions, paths, installation observations, usage, deployment and actual exploitation.
2. Join snapshots by stable project scope, ecosystem, canonical name and advisory identity. Compare versions and paths inside each group. Reassess both inputs with equivalent evidence where possible.
3. Check every affected incoming route for a candidate fix and show the blocking edge. Mark estimates. Prefer small supported changes and never force a dependency override.
4. Resolve only with comparable scope and complete relevant evidence. Keep withdrawn advisories, exceptions and package removals visible. Preserve local drift even after the lockfile changes.

## Evidence to leave

Present diff categories, remaining paths, blockers and a repeatable rescan. Include negative tests for stale evidence, a moved package and an unchanged lockfile with a new advisory.
