# 16 · Enrich with CISA KEV and FIRST EPSS

03 · Vulnerability intelligence

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 16` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Add freshness, cache and manual refresh](15-cache.md). Read its receipt for residual risks.

**Where to work** — crates/advisory/enrichment, crates/core, fixtures/feeds. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-advisory](../.agents/skills/radar-advisory/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Use consented destinations. Ingest the KEV catalog with source date and match CVE IDs. Use FIRST lookup for selected IDs and daily CSV for bulk use. Bound downloads, decompression and parse costs.
2. Represent missing, stale, absent in a dated catalog and unavailable separately. Keep EPSS probability and percentile distinct and label the prediction period.
3. Implement explainable sorting by known exploitation, supported impact evidence, upstream severity and available scores. Preserve user sorting and handle unavailable enrichment independently.

## Acceptance evidence

- [ ] Test a multi-alias finding, a legitimate zero score, no CVE, malformed feed and stale KEV data.
- [ ] Show that missing enrichment cannot erase an OSV hit or become a zero score. Include a ranking explanation in the report.

## Close this step

Edit `context/progress/16.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 16` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Complete the real CLI and source status](17-production-cli.md).
