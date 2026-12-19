# 56 · Prepare the release candidate

10 · Final checks and packaging

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 56` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Check feature parity and handoff recovery](55-parity.md). Read its receipt for residual risks.

**Where to work** — distribution jobs, docs/RELEASE-MATRIX.md, README.md, CHANGELOG.md, third-party notices. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-release](../.agents/skills/radar-release/SKILL.md)
- [radar-verify](../.agents/skills/radar-verify/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)

## Implementation

1. Run the full release matrix on available platforms for matching CLI, desktop and extension versions. Verify installer inventories, checksum manifests, bundled licenses, update behavior, credit links and absence of private data.
2. Update English documentation with exact self-build instructions, supported formats, local-only limitations, verified provider capabilities, known issues, troubleshooting and rollback. Verify branding and use a distinct public package name before distribution.
3. Prepare a release candidate checklist and draft notes. Separate engineering completion from external sign-off. Record no-go reasons for missing signing, compatibility evidence, attribution or security checks. Do not publish.

## Acceptance evidence

- [ ] Check that every advertised feature has supporting tests or is explicitly marked unavailable. Record artifact integrity and tests on actual hosts.
- [ ] Run the handoff validator, record remaining owner actions, and leave an accurate final release decision. No action should publish, tag or send data.

## Close this step

Edit `context/progress/56.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 56` then `node tools/flow.mjs check`. Never claim a target you did not test.
