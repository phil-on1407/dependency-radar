# Dependency Radar

Free, open-source, local-first desktop and CLI dependency scanner built with Rust, Tauri 2, React, TypeScript (strict), and SQLite.

No account, paid service, or AI key is required for ordinary dependency analysis.

## Privacy-first defaults

- **Local-only by default:** zero outbound requests until you review exact public package tuples and explicitly grant per-project consent.
- **Read-only scanning:** scanned repositories are never executed, installed, or modified.
- **Honest coverage:** zero findings with incomplete or 0% coverage never appears as a clean scan.
- **Redacted exports:** portable JSON and Markdown reports strip absolute host paths, secrets, and raw payloads by default.

## Quick start

```bash
# Run the shared Rust engine & CLI tests
cargo test --workspace --offline

# Run the offline sample demo in the CLI
cargo run -p philon-radar-cli --offline -- demo scan --case B --format human
cargo run -p philon-radar-cli --offline -- demo compare --from B --to D --format human

# Run JS/TS contract, type, lint, test, and build checks
pnpm check:contracts
pnpm typecheck
pnpm lint:js
pnpm test:js
pnpm build:web
```

See [docs/BUILD.md](docs/BUILD.md), [docs/PRIVACY.md](docs/PRIVACY.md), [docs/SUPPORT.md](docs/SUPPORT.md), and [docs/CONTRACTS.md](docs/CONTRACTS.md) for architecture and verification details.

## Credits & Support

Created by **Phil On** — [https://philon.net](https://philon.net)

Support development voluntarily: [Support on Ko-fi](https://ko-fi.com/philon1988) (`https://ko-fi.com/philon1988`)

## License

Proposed `Apache-2.0` (provisional — pending final distribution and trademark clearance for the working display name **Dependency Radar** and `philon-radar` namespace).
