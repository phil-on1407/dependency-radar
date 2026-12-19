# 29 · Harden the scanner and measure performance

05 · Desktop beta readiness

## Assignment

Implement this slice in the open project and verify it. Read [AGENTS.md](../AGENTS.md) and the active receipt first. Run `node tools/flow.mjs next` and confirm this task is current. Use `node tools/flow.mjs begin 29` before editing. If already active, continue from the recorded checkpoint.

Prior step: [Run usability and accessibility review](28-usability.md). Read its receipt for residual risks.

**Where to work** — crates, fixtures, integration tests, docs/QUALITY.md. Adapt names to existing conventions while preserving the shared boundaries.

**Read these project skills**
- [radar-scanner](../.agents/skills/radar-scanner/SKILL.md)
- [radar-privacy](../.agents/skills/radar-privacy/SKILL.md)
- [radar-verify](../.agents/skills/radar-verify/SKILL.md)

## Implementation

1. Build deterministic large graphs including deep, wide and cyclic data with 5,000 nodes. Measure parser and graph time separately from I/O, network, initial paint, scrolling, peak memory and cancellation.
2. Run bounded malformed-input and filesystem boundary tests using synthetic local fixtures only. Check SQLite recovery, event ordering, untrusted strings and zero egress on offline start.
3. Measure core test coverage. Add meaningful tests for failure states. Target at least 85% line coverage for the Rust core and a sub-three-second p95 for parse plus graph on a documented reference machine.

## Acceptance evidence

- [ ] Record hardware, build profile, sample size, p95 and memory. Rerun after each material optimization.
- [ ] Exercise the entire fixture regression suite. Document uncovered critical paths and defer unsupported host claims explicitly.

## Close this step

Edit `context/progress/29.json` with a concise English summary, changed paths, actual verification commands and results, remaining gaps, and the next action. For an interrupted session, keep it active or blocked with a reason. When all applicable acceptance criteria pass, use `node tools/flow.mjs finish 29` then `node tools/flow.mjs check`. Never claim a target you did not test.

Next when authorized: [Package desktop and CLI beta builds](30-desktop-packages.md).
