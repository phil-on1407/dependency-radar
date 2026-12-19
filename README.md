# Dependency Radar

Free, open-source, local-first desktop and CLI dependency scanner built with Rust, Tauri 2, React, TypeScript (strict), and SQLite.

No account, paid service, or AI key is required for ordinary dependency analysis.

## First-Run Guide (Zero Account, Offline)

Try the built-in offline sample immediately using the packaged CLI or local checkout:

```bash
# Packaged release CLI (see docs/DELIVERY.md for SHA-256 verification)
philon-radar version --json
philon-radar demo scan --case B --format human
philon-radar demo compare --from B --to D --format human

# Or run from source checkout
cargo run -p philon-radar-cli --offline -- demo scan --case B --format human
cargo run -p philon-radar-cli --offline -- demo compare --from B --to D --format human
```

## Privacy-First Defaults

- **Local-only by default:** zero outbound requests until you review exact public package tuples and explicitly grant per-project consent.
- **Read-only scanning:** scanned repositories are never executed, installed, or modified.
- **Honest coverage:** zero findings with incomplete or 0% coverage never appears as a clean scan.
- **Redacted exports:** portable JSON and Markdown reports strip absolute host paths, secrets, and raw payloads by default.
- **Offline limitations:** local-only scans build dependency inventory and structural routes without checking online vulnerability feeds (`OSV`, `CISA KEV`, `FIRST EPSS`). Missing lookup data always renders as `Unverified`.

## Supported Formats

See [docs/SUPPORT.md](docs/SUPPORT.md) for the exact adapter register. Currently supported and fixture-verified: **npm lockfile v2/v3** (physical copies, logical routes, workspaces, aliases, mixed scopes, overlapping peer warnings). Additional ecosystems are implemented in Milestone 08.

## Development & Verification

```bash
cargo test --workspace --offline
pnpm check:contracts
pnpm typecheck
pnpm lint:js
pnpm test:js
pnpm build:web
node tools/flow.mjs check
```

Key documentation:
- [Build & CLI Guide](docs/BUILD.md)
- [Delivery, Packaging & Rollback](docs/DELIVERY.md)
- [Release Matrix & Beta Gate](docs/RELEASE-MATRIX.md)
- [Quality & Performance Report](docs/QUALITY.md)
- [Privacy & Trust Boundaries](docs/PRIVACY.md)
- [Security Policy](SECURITY.md)
- [Contributing](CONTRIBUTING.md)

## Third-Party Attribution & Advisory Sources

- Open-source packages are governed by their respective licenses (Apache-2.0, MIT, BSD, ISC, etc.).
- Optional public advisory data sources (never queried without explicit per-project consent): [OSV.dev](https://osv.dev), [CISA KEV](https://www.cisa.gov/known-exploited-vulnerabilities-catalog), and [FIRST EPSS](https://www.first.org/epss/).

## Credits & Support

Created by **Phil On** — [https://philon.net](https://philon.net)

Support development voluntarily: [Support on Ko-fi](https://ko-fi.com/philon1988) (`https://ko-fi.com/philon1988`)

## License & Branding Clearance

Proposed `Apache-2.0` (see [LICENSE](LICENSE)) — provisional pending final distribution, legal, and trademark clearance for the working display name **Dependency Radar** and `philon-radar` namespace.
