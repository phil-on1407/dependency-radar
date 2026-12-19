# 31 · Evaluate the no-account beta

05 · Desktop beta readiness

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 31` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Package desktop and CLI beta builds](30-desktop-packages.md). Read its receipt for residual risks.

**Where to work** — README.md, docs/RELEASE-MATRIX.md, docs/SUPPORT.md, SECURITY.md, PRIVACY.md, CONTRIBUTING.md. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-release](../.agents/skills/radar-release/SKILL.md)
- [radar-verify](../.agents/skills/radar-verify/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Write a concise first-run guide, offline limitations, supported formats, privacy flow, contribution process and responsible reporting channel policy. Use proposed Apache-2.0 for the project and preserve third-party attribution. Document names and branding still requiring clearance.
2. Run a fresh-clone walkthrough through local scan, consent, mock lookup, Compare, export and Credits. Reconcile feature claims with tests and mark evidence gaps as release blockers.
3. Produce a beta decision, artifact list, known issues and rollback procedure. Keep the release private. Unavailable external signing may block shipping while work continues on subsequent engineering tasks.

## Acceptance evidence

- [ ] Check that a new user can complete the sample without network, subscription or AI. Validate references and creator links.
- [ ] Record actual platform outcomes and a reasoned go or hold decision. No tag, release, submission or upload.

## Close this step

Edit `context/progress/31.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 31` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Create the AI boundary and secret storage](32-ai-credentials.md).
