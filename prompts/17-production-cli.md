# 17 · Complete the real CLI and source status

03 · Vulnerability intelligence

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 17` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Enrich with CISA KEV and FIRST EPSS](16-prioritization.md). Read its receipt for residual risks.

**Where to work** — crates/cli, packages/contracts, docs/BUILD.md. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-contracts](../.agents/skills/radar-contracts/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)
- [radar-verify](../.agents/skills/radar-verify/SKILL.md)

## Implementation

1. Expose scan, list projects, explain a path and show source status in CLI human and JSON modes. Keep user-provided paths out of portable output. Require explicit reviewed policy for online use.
2. Implement stable exit codes and a separate structured error channel from docs/CONTRACTS.md. Wire the real scan stack from root selection through OSV and enrichments.
3. Document shell-independent examples for local inventory, a local consent file outside the target, cancellation and a retry with a mocked public dataset.

## Acceptance evidence

- [ ] Run subprocess tests for success with findings, no matches, incomplete data, usage error and cancellation.
- [ ] Compare normalized output against desktop and exercise non-ASCII locations, denied private targets and an unchanged dependency graph.

## Close this step

Edit `context/progress/17.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 17` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Create Projects and Overview](18-projects.md).
