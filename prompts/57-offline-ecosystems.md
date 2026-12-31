# 57 · Scan mixed ecosystems with local OSV feeds

11 · Post-release improvements

Follow [AGENTS.md](../AGENTS.md) and [the previous receipt](../context/progress/56.json).
Use [radar-advisory](../.agents/skills/radar-advisory/SKILL.md),
[radar-privacy](../.agents/skills/radar-privacy/SKILL.md),
[radar-desktop](../.agents/skills/radar-desktop/SKILL.md) and
[radar-verify](../.agents/skills/radar-verify/SKILL.md).

Extend [step 50](50-offline-index.md) so an import updates only its ecosystem.
Keep history bounded and the existing local index readable. Show the current
feed per ecosystem in Settings and explain incomplete coverage before scanning.
Keep scans and target checks offline. Preserve the original release records.

- Verify mixed offline scans, isolated refreshes, stale or absent feeds, rollback and target checks.
- Check desktop coverage, CLI exit codes and offline behavior with synthetic data.

Record evidence in `context/progress/57.json`, run `node tools/flow.mjs finish 57`
on success and check the ledger.
