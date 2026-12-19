# 15 · Add freshness, cache and manual refresh

03 · Vulnerability intelligence

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 15` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Resolve records and normalize advisory identity](14-advisory-details.md). Read its receipt for residual risks.

**Where to work** — crates/storage, crates/advisory, apps/desktop. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-advisory](../.agents/skills/radar-advisory/SKILL.md)
- [radar-desktop](../.agents/skills/radar-desktop/SKILL.md)

## Implementation

1. Cache successful positive and empty queries, record details and source timestamps separately. Use an injected clock and a configurable 24-hour default refresh window. Never cache a timeout as a miss.
2. Implement explicit Refresh now for approved sources, offline cache reads, invalidation on source or parser changes, and per-key stale/error display. Retain historical results without marking them current.
3. Map CLI and desktop coverage counts to checked, excluded, stale, unsupported and unresolved identities. Explain each gap.

## Acceptance evidence

- [ ] Use a fake clock to expire both positive and negative entries. Demonstrate a new advisory with unchanged lockfile hash.
- [ ] Simulate offline cold start, stale fallback and a record withdrawn on refresh. No offline network events are permitted.

## Close this step

Edit `context/progress/15.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 15` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Enrich with CISA KEV and FIRST EPSS](16-prioritization.md).
