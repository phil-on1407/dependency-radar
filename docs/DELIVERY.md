# Delivery, Self-Build & Packaging Guide (Step 30)

This document defines how **Dependency Radar** desktop installers and CLI archives are built, verified, installed, updated, uninstalled, and rolled back. Public release publication is intentionally disabled during beta readiness.

## Prerequisites

- **All platforms**: Node.js 22.x, pnpm 10.8.1, Rust stable (tested on 1.100.1), and locked dependencies (`--frozen-lockfile` / `--locked`).
- **Desktop installers**: Tauri CLI v2 (`cargo install tauri-cli --version "^2.0.0" --locked`).
- **Linux (Ubuntu 24.04 x64)**: `libwebkit2gtk-4.1-dev`, `build-essential`, `curl`, `wget`, `file`, `libxdo-dev`, `libssl-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `pkg-config`.
- **Windows (x64)**: Microsoft Visual Studio C++ Build Tools and WebView2 Runtime (Evergreen).
- **macOS**: Xcode Command Line Tools (arm64 or x86_64).

## Self-Build & Local CLI Archive

```bash
# 1. Build web assets & verify JS/TS workspace
pnpm install --frozen-lockfile
pnpm typecheck && pnpm lint:js && pnpm test:js && pnpm build:web

# 2. Build release CLI binary
cargo build --release --locked -p philon-radar-cli

node tools/notices.mjs

# 3. Package into gitignored dist-local/, verify exclusions, compute SHA-256, and run smoke test
node tools/package-cli.mjs
```

Desktop installer packaging matrix lives in [`.github/workflows/release-packages.yml`](../.github/workflows/release-packages.yml) (`workflow_dispatch` only; zero automatic publishing).

## Security & Signing Separation

- Untrusted CI build jobs produce **unsigned** artifacts only.
- Code signing and notarization (Apple Developer ID + notarization, Windows Authenticode EV/OV) must run in a separate protected workflow with hardware-backed or isolated secrets.
- Every packaged archive is verified by `tools/package-cli.mjs` to exclude `context/`, `.local-review/`, `prompts/`, `.env`, keys, and SQLite databases.
- Replace action version tags in `.github/workflows/release-packages.yml` with verified 40-character commit SHAs before enabling in a hosted repository.

## Install, Verify, Update & Uninstall

### CLI (`philon-radar`)

- **Verify checksum**: `shasum -a 256 -c philon-radar-0.1.0-macos-arm64.tar.gz.sha256`
- **Install**: Extract the archive and place `philon-radar` in a directory on your `PATH` (e.g., `/usr/local/bin` or `~/.local/bin`).
- **Smoke test**:
  ```bash
  philon-radar version --json
  philon-radar demo scan --case B --format json
  ```
- **Update**: Verify the new archive's SHA-256 and replace the binary. SQLite history and consent policies live separately in your OS app-data directory and are migrated forward atomically.
- **Uninstall**: Remove the `philon-radar` binary. Optionally remove the local SQLite database and cache directory via Settings or filesystem deletion.

### Desktop Application (Pending Signed Installers)

- **macOS**: Open `.dmg`, drag **Dependency Radar** into `/Applications`.
- **Windows**: Run `.msi` or NSIS installer (requires WebView2 Runtime).
- **Ubuntu Linux**: Install `.deb` via `sudo apt install ./<file>.deb` or run `.AppImage` after `chmod +x`.
- **Uninstall**: Remove the app binary/package through your OS installer manager; user scan history stays intact unless explicitly cleared.

## Rollback Procedure

1. Keep the prior verified archive/installer and its `.sha256` file.
2. Restore the previous binary or reinstall the prior desktop bundle.
3. Because SQLite migrations are additive (currently schema version `3`), back up the local database before downgrading across schema versions.
4. For beta issues, revert to offline/local-only mode via Settings → **Revoke project outbound consent** or `--mode local-only`.

## Local candidate build (Apple silicon)

Use Rust stable (tested with 1.100.1), Xcode command line tools, Node 22 and pnpm 10.8.1. Run dependency installation only in this trusted checkout. The package scripts require generated notices. Once the locked dependencies are cached the build is offline.

```sh
pnpm install --frozen-lockfile
cargo fetch --locked
pnpm build:web
export RUSTFLAGS="--remap-path-prefix=$PWD=dependency-radar --remap-path-prefix=$HOME=local"
export CARGO_PROFILE_RELEASE_STRIP=none
cargo build --locked --offline --release -p philon-radar-desktop --features tauri/custom-protocol
cargo build --locked --offline --release -p philon-radar-cli
for bin in target/release/philon-radar target/release/philon-radar-desktop; do
  /usr/bin/strip -S -x "$bin"
  codesign --force --sign - "$bin"
done
node tools/notices.mjs
node tools/package-macos.mjs
node tools/package-cli.mjs
node tools/package-vsix.mjs
(cd dist-local && shasum -a 256 -c *.sha256)
```

Open the app bundle in dist-local. The ZIP contains the same application. The ad hoc signature only provides local integrity. Developer ID and notarization remain pending. No updater or marketplace publication runs. If macOS blocks a downloaded bundle, build locally or request a signed release. Do not disable OS protections. If an offline index is stale or missing, review a matching feed in Settings. A missing workspace or partial lock should be fixed in the source project by its owner. Restore the previous verified archive and a compatible database backup to roll back. Keep archive checksums separately. Automatic downgrade of a database schema is unsupported.

### Local arm64 disk image

After verifying the app produced by `node tools/package-macos.mjs`, run `node tools/package-dmg.mjs` on macOS. It stages the app and an Applications shortcut in a temporary folder, checks the app signature, creates a read-only disk image and verifies the image before writing its SHA-256 file. Run `(cd dist-local && shasum -a 256 -c *.sha256)`. The local ad hoc signature is for self-build testing. Public distribution remains disabled.
