# 63 · Compare CycloneDX 1.7 build inventories locally

Read [AGENTS.md](../AGENTS.md) and [step 62](../context/progress/62.json).
Use [radar-contracts](../.agents/skills/radar-contracts/SKILL.md), [radar-privacy](../.agents/skills/radar-privacy/SKILL.md), [radar-interface](../.agents/skills/radar-interface/SKILL.md), [radar-verify](../.agents/skills/radar-verify/SKILL.md), [radar-release](../.agents/skills/radar-release/SKILL.md).

The [CycloneDX specification](https://cyclonedx.org/specification/overview/) added 1.7 on 2025-10-21.
[Grype issue 3373](https://github.com/anchore/grype/issues/3373) reported a reader compatibility gap on 2026-04-17. [Syft added reader support](https://github.com/anchore/syft/pull/4967) on 2026-06-11.
Accept the common JSON inventory profile in Reports and the CLI. Keep generation at 1.6, comparisons local and protocol v1 stable. Never infer execution or clear a finding from a build inventory.

- Test 1.6 and 1.7 comparisons, incomplete evidence, desktop and CLI parity, and release gates.

Prepare v1.2.1 from the released v1.2 line. Require successful smoke and all platform builds for the same main commit before tagging. Preserve prior releases and verify every public package against SHA256SUMS.
