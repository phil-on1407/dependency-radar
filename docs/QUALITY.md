# Quality, Performance & Hardening Report (Step 29)

This document records actual measured benchmarks, hardening checks, and honest coverage gaps for **Dependency Radar**. No unmeasured numbers or synthetic pilot results are included.

## 1.2 Network preview · 2026-12-31

The native macOS 15.7.7 trial restricted the numeric sampler to a loopback fixture PID. TCP and connected UDP over IPv4 and IPv6 each matched a known 131,072-byte send increment. In an exploratory sample, 20 short connections opened and closed between snapshots and none appeared as individual peers at the next reading. A continuous CSV pipe did not deliver small batches every second. The preview therefore requests one bounded snapshot per tick. Process totals and peer deltas stay separate.

The collector caps input at 4 MiB, 160 processes, 4,096 socket rows and 1,200 retained peers. A frame above 1 MiB ends the session. Only one frame awaits acknowledgement. Missing acknowledgements trigger shutdown. Tests cover counter resets, PID reuse, duplicate rows, withheld owners, IPv6 zones, saturation, pause boundaries, review hints and interrupted channels.

The timed soak ran on the initial optimized model for 1,800.01 seconds with 1,801 synthetic snapshots of 100 processes and 1,000 flows. It passed its retention, frame size and count assertions. The largest serialized view was 330,847 bytes. The process used 5.46 user seconds and 0.19 system seconds. The timing wrapper could not read the system clock rate for its detailed resource summary. Independent RSS observations were 25,360 KiB at 20:48 elapsed and 22,176 KiB at 28:51. This run preceded the final hint, address classification and owner-grouping corrections. The final model was checked separately.

On Apple silicon, the optimized synthetic replay covered 1,801 samples, 100 processes and 1,000 flows. The accelerated test took 0.27 seconds and reached 16,629,760 bytes maximum RSS versus 4,128,768 for the no-collection test executable. A separate three-second loopback channel check, including a pause, used 0.06 user seconds and 0.02 system seconds. These observations exclude ordinary user application traffic and native WebView rendering. They cannot certify a whole-app CPU or memory budget.

The 5,000-node release regression passed with a combined p95 of 20.69 ms wide, 449.60 ms deep and 564.59 ms cyclic. See the [test receipt](../context/progress/61.json).

## Build 9 release verification · 2026-12-20

The Apple silicon release run used the same three generated inputs and ten repetitions per shape. Parse, tree and graph p95 combined were 19.00 ms wide, 429.88 ms deep and 520.77 ms cyclic. The complete standalone test executable measured 63,897,600 bytes maximum resident set size via `/usr/bin/time -l`. This excludes the compiler, WebView and network.

The [5,000-dependency cancellation test](../crates/engine/tests/scan_consent.rs) reproduced a false Completed result when a caller canceled during analysis without a database. The corrected release run took 3.71 ms after the Resolving callback and 5.48 ms after the Analyzing callback to return Canceled. These are individual measurements at progress boundaries. They do not bound a blocked network request or the middle of a parser call.

## Reference Environment

- **Hardware**: Apple M3 Pro (arm64), 18 GB RAM (`19327352832` bytes)
- **OS**: macOS 15.7.7 (darwin arm64)
- **Toolchain**: `rustc 1.100.1 (20ddd0171 2026-11-25)`
- **Build profile**: `--release` (optimized)
- **Sample size**: 10 iterations per topology (`SAMPLES = 10`)
- **Test file**: [`crates/parsers/tests/perf_hardening.rs`](../crates/parsers/tests/perf_hardening.rs)

## 5,000-Node Performance Benchmarks (Target: p95 < 3,000 ms)

Measured separately from disk I/O, network requests, UI initial paint, and scrolling:

| Topology | Lockfile Bytes | Occurrences | Edges | Tree Returned | Graph Paths | Parse p50 / p95 | Tree p50 / p95 | Graph p50 / p95 | Combined p50 / p95 | Target |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| **Wide** | 362,910 | 5,001 | 5,000 | 5,000 | 1 | 8.69 / 10.61 ms | 5.80 / 10.29 ms | 2.24 / 2.52 ms | **16.84 / 21.17 ms** | Pass |
| **Deep** | 461,227 | 5,002 | 5,025 | 5,000 | 6 | 460.83 / 621.33 ms | 26.63 / 60.90 ms | 3.09 / 3.90 ms | **500.23 / 651.43 ms** | Pass |
| **Cyclic** | 447,002 | 5,002 | 7,001 | 5,000 | 0 | 508.31 / 558.72 ms | 7.62 / 15.12 ms | 3.41 / 9.93 ms | **519.56 / 583.77 ms** | Pass |

**Observations**:
- Combined parse + tree + Why-Installed graph p95 is **21 ms – 651 ms**, well under the 3,000 ms p95 budget across all three topologies.
- `deep` and `cyclic` parse times (~460–510 ms) are dominated by ancestor/node resolution traversal in `crates/parsers/src/npm/mod.rs` rather than JSON decoding; tracked as a future optimization candidate if >20,000-node repositories are targeted.
- Build 9 adds the RSS and cancellation checks above. Scrolling frame times for a 5,000-row tree remain unmeasured.

## Hardening & Security Verification

- **Malformed JSON & wrong types**: Truncated lockfiles and mismatched field types (`lockfileVersion` string, `packages` array) emit structured `DiagnosticIssue` entries without panicking.
- **Path boundary enforcement**: Relative lockfile traversal (`../outside/package-lock.json`) and absolute paths (`/etc/passwd`) are rejected with `invalid_lockfile_path`.
- **Untrusted strings**: Hostile package names (`<script>alert(1)</script>`, `$(rm -rf /)`, control characters) are parsed strictly as inert data and never executed or interpolated into shell commands.
- **SQLite recovery & atomicity**: `corrupted_sqlite_file_returns_clean_error_without_panic` confirms invalid database headers return `Err` cleanly. `preserves_latest_good_snapshot_across_canceled_and_failed_writes` confirms canceled/failed writes never clobber the last good snapshot and survive reopen under WAL mode.
- **Zero egress offline**: Verified by `AccessibilityJourneys.test.tsx` (zero demo or outbound calls on cold start) and consent allowlist tests across `crates/advisory` and `crates/engine`.
- **Note on `rust-objcopy` warning**: The host Rust toolchain reported a missing `libLLVM.dylib` while stripping debug info during `--release` build; the test binary itself compiled and passed cleanly.

## Code Coverage & Pending Gaps

- **Core line coverage** reached 86.90% (2,049 of 2,358 executable lines) on macOS arm64 with Rust 1.100.1 on 2026-12-20. Run `rustup component add llvm-tools-preview` and `node tools/core-coverage.mjs`. The Linux smoke job enforces the 85% minimum. The script merges the core package unit and integration test profiles using the active toolchain's LLVM binaries. It measures library code under `crates/core/src`, excluding the schema generator and trailing inline test modules. This metric does not cover the UI or other crates.
- **Cross-OS hardening**: Windows NTFS symlink/path-case edge cases and Linux WebKitGTK memory behavior are **Pending** until CI runners execute them.
- **Clippy** passed with warnings denied in the [build 6 checks](../context/progress/56.json). The missing-tool note from step 29 is superseded. See the [later release benchmark](RELEASE-MATRIX.md#post-audit-release-performance) for the latest recorded latency results.
- **Cyclic `Why installed?` graph path note**: In the synthetic `cyclic` fixture, `graph_paths=0` because `cyc-hub` is reachable only through a 5-node cycle starting from `cyc-0-0`, and the reverse-edge graph returned cleanly without looping or panicking. Confirming cycle-entry path presentation in `crates/core/src/graph.rs` is noted for follow-up refinement if needed.
