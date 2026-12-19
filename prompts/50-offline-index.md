# 50 · Build an offline advisory index

09 · Offline use, automation and portfolio

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 50` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Support Flutter and Dart](49-pub.md). Read its receipt for residual risks.

**Where to work** — crates/advisory/offline, crates/storage, apps/desktop/settings. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-advisory](../.agents/skills/radar-advisory/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)
- [radar-desktop](../.agents/skills/radar-desktop/SKILL.md)

## Implementation

1. Add user-initiated download or local import of ecosystem-scoped OSV data. Show source, date, size, integrity status, license notes and disk budget before use. Keep update permission separate from scans.
2. Bound archive entries and expansion, reject traversal, validate schema, account for withdrawals and absent ecosystems, stage a new database and swap only after integrity checks. Preserve the previous generation on failure.
3. Expose local-index status, refresh history, deletion, staleness and coverage per ecosystem. Use the matching comparator from the live adapter. Do not bundle external data without validating its redistribution terms.

## Acceptance evidence

- [ ] Test corrupt archives, interrupted imports, insufficient disk, withdrawal, rollback, incomplete feeds and a stale generation.
- [ ] Compare local and recorded API outcomes for the same source date. Assert zero egress when scanning offline.

## Close this step

Edit `context/progress/50.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 50` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Add SBOM import and export](51-sbom.md).
