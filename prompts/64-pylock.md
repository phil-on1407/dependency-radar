# 64 · Scan Python pylock inventories and dependency references

Read [AGENTS.md](../AGENTS.md) and [step 63](../context/progress/63.json).
Use [radar-parse](../.agents/skills/radar-parse/SKILL.md), [radar-scanner](../.agents/skills/radar-scanner/SKILL.md), [radar-contracts](../.agents/skills/radar-contracts/SKILL.md), [radar-privacy](../.agents/skills/radar-privacy/SKILL.md), [radar-interface](../.agents/skills/radar-interface/SKILL.md), [radar-editor](../.agents/skills/radar-editor/SKILL.md), [radar-verify](../.agents/skills/radar-verify/SKILL.md) and [radar-release](../.agents/skills/radar-release/SKILL.md).

[Packaging 26.0](https://packaging.pypa.io/en/latest/changelog/) added pylock support on 2026-01-20 and [Trivy](https://github.com/aquasecurity/trivy/discussions/10546) announced scanning on 2026-04-17. [Trivy issue 11411](https://github.com/aquasecurity/trivy/issues/11411) reported lost name-only references on 2026-10-14.

Extend the shared Python reader beyond uv and Poetry to the [pylock 1.0 profile](https://packaging.python.org/en/latest/specifications/pylock-toml/). Keep marker variants separate. Resolve unique package references within each lock and expose gaps. Never evaluate a marker, follow an artifact link or infer installation. Keep protocol v1 and explicit public lookup approval.

- Test local discovery, unique and ambiguous edges, offline matching, private sources, malformed files and release gates.

Prepare v1.2.2 on the 1.2 line. Require successful smoke and all four platform packages on the same main commit before tagging. Verify all 16 public packages against SHA256SUMS.
