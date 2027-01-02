# Delivery, Self-Build & Packaging Guide (Step 30)

This document defines how **Dependency Radar** desktop installers and CLI archives are built, verified, installed, updated, uninstalled, and rolled back. The v1.2.2 tag has an explicit publication path. Ordinary branch pushes and manual packaging runs cannot publish a release.

## Prerequisites

- **All platforms**: Node.js 22.x, pnpm 10.8.1, Rust stable (tested on 1.100.1), and locked dependencies (`--frozen-lockfile` / `--locked`).
- **Desktop installers** use the workspace-pinned `@tauri-apps/cli` 2.13.1. Install dependencies with `pnpm install --frozen-lockfile` and verify `pnpm --filter @philon-radar/desktop exec tauri --version`.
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

### Verify release candidates without publishing

[Release packaging](../.github/workflows/release-packages.yml) checks native macOS arm64 and x64, Ubuntu x64 and Windows x64. Changes to the packaging scripts or workflow on main trigger verification with artifact retention disabled. Regular smoke jobs also build disposable CLI and VSIX archives from the debug binary. Never distribute smoke packages.

Only an owner-authorized push of tag `v1.2.2` in `phil-on1407/dependency-radar` publishes the matching 1.2.2 build. The workflow downloads the four target artifacts from that run, checks the 16 package digests and both download tables, requires the matching main smoke run to pass, then checks the GitHub draft against the local SHA-256 manifest. An existing release or draft stops publication. The release job alone has repository write permission. Marketplace publishing is excluded.

A manual dispatch can omit the desktop jobs. Leave **retain_artifacts** off for a dry run. An explicitly authorized manual dispatch can retain unsigned candidates for seven days. Manual runs create no releases, tags or marketplace listings.

To build an installer from a trusted checkout, install locked dependencies, run `node tools/notices.mjs`, run `pnpm build:web` and change to `apps/desktop`. Use `pnpm exec tauri build --ci --no-sign --config src-tauri/tauri.release.conf.json --bundles dmg` on macOS. Use `deb,appimage` on Linux or `nsis,msi` on Windows. The release configuration includes LICENSE, NOTICE and the generated third-party inventory. Before distribution, run installer checks on a fresh host and complete the protected signing steps below.

To cross-check Intel artifacts on Apple silicon, build both binaries with `--target x86_64-apple-darwin` and set `RADAR_TARGET=x86_64-apple-darwin` for each package script. Output goes under `dist-local/x86_64-apple-darwin`. Running an Intel CLI through Rosetta does not certify native Intel hardware.

## Security & Signing Separation

- Untrusted CI build jobs produce **unsigned** artifacts only.
- Code signing and notarization (Apple Developer ID + notarization, Windows Authenticode EV/OV) must run in a separate protected workflow with hardware-backed or isolated secrets.
- Every packaged archive is verified by `tools/package-cli.mjs` to exclude `context/`, `.local-review/`, `prompts/`, `.env`, keys, and SQLite databases.
- Workflow actions use full commit SHAs. Review updated pins before accepting changes.

## Install, Verify, Update & Uninstall

### CLI (`philon-radar`)

- **Verify checksum**: `shasum -a 256 -c philon-radar-1.2.2-macos-arm64.tar.gz.sha256`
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
3. Back up scan history and the offline index first. Version 1.0 can read the database but selects one active ecosystem and prunes history across all ecosystems on its next import.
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

After verifying the app produced by `node tools/package-macos.mjs`, run `node tools/package-dmg.mjs` on macOS. It stages the app and an Applications shortcut in a temporary folder, checks the app signature, creates a read-only disk image and verifies the image before writing its SHA-256 file. Run `(cd dist-local && shasum -a 256 -c *.sha256)`. The local ad hoc signature is for self-build testing. This command does not publish the image.
