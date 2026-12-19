# Shared decisions

Initial brief, December 19, 2026. This register tracks durable choices. The current step comes from context/progress. Record decisions that materially affect later work with date, reason, alternatives, consequences and superseded entry. Keep transient notes in the active receipt.

| ID | Decision | Rationale or status |
|---|---|---|
| 01 | Dependency Radar is the working display name. Use a configurable philon-radar namespace. | Another project uses the public name. Review before release. No external registration has been performed. |
| 02 | All user-facing and development artifacts in English. | Applies to AI prompts and defaults as well as UI and output. |
| 03 | Desktop and CLI first, editor next. Rust owns all scanner logic. | Same results across Windows, macOS, Ubuntu, VS Code and Cursor. |
| 04 | Free and open source, Apache-2.0 proposed, no paid gating. | Owner to review distribution and third-party notices before release. |
| 05 | Detect locally, approve public queries, optional user-key AI. | Keep source, paths and sensitive metadata under the developer's control. |
| 06 | npm v2/v3 first, then RubyGems and the rest of the adapter matrix. | Exercise multi-stack Rails and frontend repositories early after the editor milestone. |
| 07 | Show exactly what was checked. | Version matches alone do not establish reachability, exploitation or machine compromise. |
| 08 | Creator Phil On, https://philon.net and https://ko-fi.com/philon1988 | Display in application, extension and README. Voluntary contributions only. |
| 09 | Deterministic layered DAG SVG layout + Web Worker for `Why installed?` graph. | Offline-first lightweight equivalent to React Flow/ELK with zero extra external runtime deps; runs off the main thread via Web Worker with async microtask fallback in headless/jsdom tests. |
| 10 | `crates/ai` defines a `SecretStore` trait with `SessionSecretStore` (`zeroize::Zeroizing`) and `SimulatedVaultStore`, deferring external `keyring` crate until online Cargo fetch is authorized. | Preserves origin-bound credential isolation, zero CLI args, and zero raw keys in UI/SQLite/logs while keeping the entire workspace buildable offline against existing `Cargo.lock`. |
