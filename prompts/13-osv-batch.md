# 13 · Implement OSV batch lookups

03 · Vulnerability intelligence

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 13` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Build the local scan and consent workflow](12-scan-modes.md). Read its receipt for residual risks.

**Where to work** — crates/advisory/osv, fixtures/osv. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-advisory](../.agents/skills/radar-advisory/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Read the current OSV querybatch API reference from docs/SOURCES.md. Deduplicate approved exact tuples while retaining fan-out to all occurrences. Batch behind a bounded concurrency queue.
2. Map response order back to original inputs. Carry each next_page_token only with its own query. Validate response length and repeated tokens. Preserve partial evidence on cancellation.
3. Handle timeouts, retryable errors, Retry-After, rate limits and validation problems without logging payloads.

## Acceptance evidence

- [ ] Replay a batch where only the second and fourth keys paginate and one later fails. Assert no cross-assignment or lost successful pages.
- [ ] Test duplicate keys, zero matches, short results, invalid data and cancellation. A missing page must block a clean result.

## Close this step

Edit `context/progress/13.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 13` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Resolve records and normalize advisory identity](14-advisory-details.md).
