# 62 · Verify and release Dependency Radar v1.2

Read [AGENTS.md](../AGENTS.md) and [step 61](../context/progress/61.json).
Use [radar-release](../.agents/skills/radar-release/SKILL.md) and
[radar-verify](../.agents/skills/radar-verify/SKILL.md).

The owner authorized commit, push and GitHub release v1.2 for version 1.2.0.
Retain earlier tags and keep Network a macOS desktop preview. Use the existing
tag-specific publication job with the matching main CI and digest gates.

- Run the four remaining opt-in tests and verify the version, package manifest and download links.

After publication, compare all public downloads against SHA256SUMS.
