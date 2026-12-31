# 61 · Implement the macOS Network preview for 1.2

Follow [AGENTS.md](../AGENTS.md) and [the proposal](../docs/NETWORK-PLAN.md).
Use [radar-desktop](../.agents/skills/radar-desktop/SKILL.md),
[radar-privacy](../.agents/skills/radar-privacy/SKILL.md),
[radar-interface](../.agents/skills/radar-interface/SKILL.md)
and [radar-verify](../.agents/skills/radar-verify/SKILL.md).

Build the desktop-only preview at the evidence tier supported by an isolated
macOS trial. Use synthetic traffic and disposable profiles for verification.
Keep repository workflows independent and do not publish a release.

- Verify scoped counters and consent, session lifecycle, app and peer evidence, review hints and desktop regression tests.
