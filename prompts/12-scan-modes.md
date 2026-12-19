# 12 · Build the local scan and consent workflow

02 · Repository scanning and data quality

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 12` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Persist projects and atomic snapshots](11-storage.md). Read its receipt for residual risks.

**Where to work** — crates/core, crates/cli, apps/desktop, docs/PRIVACY.md. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)
- [radar-desktop](../.agents/skills/radar-desktop/SKILL.md)
- [radar-interface](../.agents/skills/radar-interface/SKILL.md)

## Implementation

1. Connect discovery, parser, optional drift and storage to a real scan. Make Local only the default. List package identities, exclusions and destinations before any online mode is granted.
2. Add a project-specific policy for reviewed public identities and destinations. Refuse private, unknown, local or unapproved packages, including unseen items on a later scan. Provide one-time and remembered permission with revocation.
3. Render progress, cancellation and retry states. Keep fixture transport isolated. Before the live client exists show lookup as unavailable.

## Acceptance evidence

- [ ] Scan a real temporary repository offline with an empty cache. The result must say Not checked and include counts.
- [ ] Capture an allowlisted fake request. Assert no paths, private names, raw files, hidden redirects or traffic after revocation.
- [ ] Apply [UI.md](../docs/design/UI.md) and save the relevant visual, narrow-layout and keyboard evidence from [REVIEW.md](../docs/design/REVIEW.md).

## Close this step

Edit `context/progress/12.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 12` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Implement OSV batch lookups](13-osv-batch.md).
