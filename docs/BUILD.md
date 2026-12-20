# Build and development guide

Dependency Radar uses a shared Rust engine, a Tauri 2 desktop shell (React, TypeScript strict, Vite), and a pnpm JavaScript workspace.

## Pinned toolchains

- **Rust**: `stable` (tested with 1.100.1). Include `rustfmt`, `clippy` and `llvm-tools-preview` for release checks. The workspace metadata alone does not establish the minimum version for all platform dependencies.
- **Node.js**: `>= 22.0.0` (verified on `v22.24.0`)
- **pnpm**: `10.8.1` (pinned via `packageManager` in root `package.json`)
- **Tauri**: `2.x`

## Platform prerequisites

### macOS
- Xcode Command Line Tools (`xcode-select --install`)
- Rust via `rustup`
- Node.js 22+ and `pnpm` (`corepack enable`)

### Ubuntu (22.04 / 24.04)
- `sudo apt-get update && sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev pkg-config`
- Rust via `rustup`, Node.js 22+, and `pnpm`

### Windows (x64)
- Visual Studio Build Tools with "Desktop development with C++"
- Microsoft Edge WebView2 Runtime (preinstalled on Windows 11)
- Rust via `rustup`, Node.js 22+, and `pnpm`

## Workspace commands (run from repository root)

| Command | Purpose |
|---|---|
| `pnpm install` | Install JS/TS workspace dependencies from `pnpm-lock.yaml` |
| `node tools/core-coverage.mjs` | Verify core library line coverage of at least 85% |
| `cargo test --workspace` | Run all Rust unit and integration tests |
| `cargo run -p philon-radar-cli -- version` | Print human-readable CLI version and brand identity |
| `cargo run -p philon-radar-cli -- version --json` | Print JSON version metadata to stdout |
| `cargo run -p philon-radar-cli -- demo scan --case B --format json` | Run offline fixture scan for case B (stdout JSON, diagnostics on stderr) |
| `cargo run -p philon-radar-cli -- demo scan --case D --format human` | Run incomplete offline case D (exits with code `3`) |
| `cargo run -p philon-radar-cli -- demo compare --from A --to B --format human` | Compare fixture snapshots A → B (`remaining`) |
| `cargo run -p philon-radar-cli -- demo compare --from B --to C --format json` | Compare fixture snapshots B → C (`resolved_in_lockfile`) |
| `cargo run -p philon-radar-cli -- demo compare --from B --to D --format json` | Compare fixture snapshots B → D (`unverified`, exits with code `3`) |
| `cargo run -p philon-radar-cli -- discover --path <repo> --format human` | Bounded read-only discovery preview (never mutates target) |
| `cargo run -p philon-radar-cli -- scan --path <repo> --mode local-only --format json` | Offline local-only repository scan (advisories marked Not checked) |
| `cargo run -p philon-radar-cli -- scan --path <repo> --mode offline-index --consent-file <outside-consent.json> --advisory-dataset <dataset.json> --db <radar.sqlite3> --format json` | Deterministic scan with external consent file and offline advisory dataset |
| `cargo run -p philon-radar-cli -- explain --path <repo> --package <name> --format human` | Trace every physical copy and logical route for `<name>` |
| `cargo run -p philon-radar-cli -- projects --db <radar.sqlite3> --format json` | List saved projects without exposing host paths |
| `cargo run -p philon-radar-cli -- sources --format human` | Display default mode, allowlisted origins, and cache count |
| `pnpm typecheck` | Run strict TypeScript type checks across all JS/TS packages |
| `pnpm lint` | Run ESLint and `cargo clippy --workspace --all-targets -- -D warnings` |
| `pnpm lint:js` | Run ESLint only |
| `pnpm test` | Run Rust and JS/TS test suites |
| `pnpm test:js` | Run Vitest suites across all JS/TS packages |
| `pnpm build:web` | Typecheck and build Vite desktop frontend assets |
| `pnpm build` | Build frontend assets and entire Rust workspace |
| `pnpm check:flow` | Validate prompts, skill mirrors, and progress receipts |
| `pnpm check:contracts` | Verify versioned JSON schema and TypeScript contract parity |
| `cargo run -p philon-radar-core --bin export-schema` | Regenerate `packages/contracts/schemas/protocol-v1.schema.json` and protocol golden fixtures |

## Attribution

Created by [Phil On](https://philon.net) · [Support on Ko-fi](https://ko-fi.com/philon1988).
