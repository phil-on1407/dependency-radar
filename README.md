# Dependency Radar

![Dependency Radar shows two paths to Lodash. The runtime path uses 4.17.21, while report-builder still uses the affected 4.17.20.](docs/assets/image-cover.png)

**Why is the CVE still open after you updated Lodash?** Another dependency may still pin an older copy. Dependency Radar traces each copy back to the direct dependency you control, so you can review a fix and verify it with a fresh scan.

Dependency Radar is free, open source and local-first. The desktop app, CLI and editor extension share one Rust scanner. You can inspect a project without an account, subscription or AI key.

[Project status](docs/STATUS.md) · [Install](#install) · [Build from source](#build-from-source) · [First scan](#first-scan) · [Scan a project](#scan-a-project) · [Network on macOS](#network-preview-on-macos) · [CLI guide](#cli-guide) · [Supported formats](#supported-formats) · [Troubleshooting](#troubleshooting)

**Already installed?** Open a local repository in the desktop app or run `philon-radar scan --path /path/to/your/project --mode local-only --format human`. An API key is unnecessary for either option.

## Install

The [Network preview](#network-preview-on-macos) is available in the macOS desktop app. Dependency scanning continues to work on macOS, Windows and Linux.

### Download Dependency Radar v1.2.2

Pick the row for your computer. The **desktop app**, **CLI** and **VSIX** each work independently. The VSIX includes its own CLI.

| Operating system | Desktop installer | Command line | VS Code / Cursor |
|---|---|---|---|
| macOS · Apple silicon | [DMG](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-desktop-1.2.2-macos-arm64.dmg) · [ZIP](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-desktop-1.2.2-macos-arm64.zip) | [TAR.GZ](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-1.2.2-macos-arm64.tar.gz) | [VSIX](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-1.2.2-darwin-arm64.vsix) |
| macOS · Intel | [DMG](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-desktop-1.2.2-macos-x64.dmg) · [ZIP](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-desktop-1.2.2-macos-x64.zip) | [TAR.GZ](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-1.2.2-macos-x64.tar.gz) | [VSIX](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-1.2.2-darwin-x64.vsix) |
| Windows · x64 | [Setup EXE](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-desktop-1.2.2-windows-x64.exe) · [MSI](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-desktop-1.2.2-windows-x64.msi) | [ZIP](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-1.2.2-windows-x64.zip) | [VSIX](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-1.2.2-win32-x64.vsix) |
| Linux · x64 | [DEB](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-desktop-1.2.2-linux-x64.deb) · [AppImage](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-desktop-1.2.2-linux-x64.AppImage) | [TAR.GZ](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-1.2.2-linux-x64.tar.gz) | [VSIX](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/philon-radar-1.2.2-linux-x64.vsix) |

[Release notes and all downloads](https://github.com/phil-on1407/dependency-radar/releases/tag/v1.2.2) · [SHA256SUMS](https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/SHA256SUMS)

**Signing status** — The macOS app is ad hoc signed and has no Apple notarization. Windows packages have no Authenticode signature. Linux packages and editor extensions are unsigned. If your operating system blocks a download, keep its protections enabled and [build from source](#build-from-source).

### Verify your download

Download `SHA256SUMS` from the same release. Compare the SHA-256 value for your exact filename before installing. Replace the example filename with the one you downloaded.

```sh
# macOS
shasum -a 256 philon-radar-desktop-1.2.2-macos-arm64.dmg
# Linux
sha256sum philon-radar-desktop-1.2.2-linux-x64.deb
```

```powershell
# Windows PowerShell
Get-FileHash .\philon-radar-desktop-1.2.2-windows-x64.exe -Algorithm SHA256
```

### Desktop for macOS

Choose Apple silicon for an M-series chip or Intel for an Intel processor in **About This Mac**. Open the DMG and drag **Dependency Radar.app** to **Applications**. For the ZIP, extract the app and move it to **Applications**.

### Desktop for Windows

Choose **Setup EXE** for interactive installation or **MSI** for Windows Installer. Run one installer, then open **Dependency Radar** from Start. The app uses Microsoft Edge WebView2 Runtime.

### Desktop for Linux

On Ubuntu 24.04 x64, install the DEB from the download directory.

```sh
sudo apt install ./philon-radar-desktop-1.2.2-linux-x64.deb
```

For a portable installation on a compatible x64 distribution, make the AppImage executable and run it.

```sh
chmod +x philon-radar-desktop-1.2.2-linux-x64.AppImage
./philon-radar-desktop-1.2.2-linux-x64.AppImage
```

### Install the CLI

On macOS or Linux, use the matching archive name. This example uses Apple silicon.

```sh
bundle=philon-radar-1.2.2-macos-arm64
tar -xzf "$bundle.tar.gz"
mkdir -p "$HOME/.local/bin"
install -m 755 "$bundle/philon-radar" "$HOME/.local/bin/philon-radar"
export PATH="$HOME/.local/bin:$PATH"
philon-radar version --json
```

On Windows, extract the CLI ZIP, open PowerShell in the folder containing `philon-radar.exe` and run `.\philon-radar.exe version --json`. The version should be `1.2.2` and the protocol major should be `1`.

### VS Code and Cursor

1. Download the VSIX for the editor host's operating system and CPU.
2. In the Command Palette, run **Extensions: Install from VSIX...** and select the file. For example, on a Windows x64 host you can also run `code --install-extension philon-radar-1.2.2-win32-x64.vsix`.
3. Open a trusted local folder. Run **Dependency Radar: Scan Workspace** and select a folder if the workspace contains several.
4. Open **Findings & Coverage** in the Dependency Radar sidebar. Check diagnostics for file locations and incomplete evidence.

**Scan Workspace** stays local. **Scan with Offline OSV Index** checks public versions against a reviewed SQLite index you select outside your workspace. **Review and Scan with OSV** lets you choose exact public versions and confirm a single online scan. **Manage Editor AI Key** and **Explain Finding with AI** use separate editor credentials and a reviewed payload. Cursor and remote workspaces have not been independently verified. See the [editor guide](apps/vscode/README.md) for commands and removal.

### Build from source

Open a terminal in the Dependency Radar source folder containing `Cargo.toml` and `pnpm-workspace.yaml`. Run the build commands in this trusted checkout only. Projects you scan need no installation.

- **CLI** requires stable Rust, Cargo and a native compiler.
- **Desktop and editor builds** also require Node.js 22 or later and pnpm 10.8.1. The first build may download dependencies.

| Platform | Desktop prerequisites |
|---|---|
| macOS | Xcode Command Line Tools |
| Ubuntu | WebKitGTK 4.1 development files, C/C++ build tools, OpenSSL and the other [system packages](docs/BUILD.md) |
| Windows | Visual Studio Build Tools with Desktop development with C++ and the WebView2 Runtime |

#### Build the CLI

You can build the CLI without installing frontend dependencies.

```sh
cargo build --locked --release -p philon-radar-cli
./target/release/philon-radar version --json
export PATH="$PWD/target/release:$PATH"
```

On Windows, run `.\target\release\philon-radar.exe` and use the full executable path in place of `philon-radar` below.

#### Run the desktop app

Build the frontend and launch the native Tauri app with embedded assets.

```sh
pnpm install --frozen-lockfile
pnpm build:web
cargo run --locked --release -p philon-radar-desktop --features tauri/custom-protocol
```

For development, run `pnpm dev:desktop` in one terminal and `cargo run --locked -p philon-radar-desktop` in another. The browser preview alone cannot open local repositories.

#### Build the editor extension

After installing the workspace dependencies and building the release CLI, run the following commands on the target host.

```sh
node tools/notices.mjs
node tools/package-vsix.mjs
```

Install the resulting file from `dist-local/` using the [VSIX instructions](#vs-code-and-cursor). For the standalone app and CLI archives, see the [packaging guide](docs/DELIVERY.md#local-candidate-build-apple-silicon).

## First scan

1. In **Overview**, select **Open project**, paste the project root and choose **Add folder**. On macOS you can use **Browse…** to fill the path. Dependency Radar prepares the file list without running an advisory check.
2. Choose **Scan mode**. **OSV online** shows the exact public package versions to be submitted. **Offline OSV index** uses a feed imported in Settings. Review the list and press **Scan** to check the prepared inventory. For online scans this also authorizes the displayed public keys for this project for 30 days.
3. Check the coverage summary and expand **View files and checksums**. **Fix first** and **Findings** show advisory IDs, CVE aliases, CVSS scores and upstream fix candidates where available. Select **Review fixes** to inspect the parent constraint and next steps. Missing source evidence is shown explicitly.
4. Select **Dependencies → Graph**, search for a package your project uses and select a version. The inspector shows the parent, scope and source file. The cover illustrates two possible paths to Lodash. Your graph comes from your own files.
5. After changing a dependency, click **Rescan** to read the files again. Choose **Compare** and select a saved baseline.

**View saved** opens the previous snapshot without reading the repository. **Rescan** starts a new scan. Use **Project → Manage projects** to choose another folder. The desktop app never falls back to sample data. The separate CLI `demo` command is an explicit offline diagnostic for contributors.

### Check offline coverage

**Before scanning**, choose **Offline OSV index**. In this example project, the npm feed is current and the RubyGems feed is stale. You can scan now for a partial result or select **Manage feeds** to [import a current feed](#enable-advisory-checks) first.

![Offline scan setup for the sample Storefront project. One of two public versions has a current feed.](docs/assets/guide/scan-setup.png)

**After scanning**, select **Inspect gaps** in Overview. Here, `RubyGems/mini-util@1.2.3` is still unchecked. Select **Manage feeds**, import the updated RubyGems feed, then return to Overview and choose **Rescan**. Check that the count changes from **1 of 2** to **2 of 2** before drawing conclusions.

![Expanded coverage panel identifying the unchecked RubyGems version and the Manage feeds button.](docs/assets/guide/scan-coverage.png)

### Add multiple projects

1. Open **Project → + Add project**. Choose **Local folder** to paste a path or use **Browse…** on macOS. Choose **Add folder**, select a scan mode and press **Scan**.
2. For a public repository, select **GitHub URL**, paste a repository URL such as `https://github.com/owner/repo` and select **Add GitHub project**. Use the repository root without credentials, branch or query parameters.
3. Return to **Project** to add more. Expand **Local folders** or **GitHub repositories**, then expand a project to see its files, parent chains and lookup controls. **Scan…** prepares the current inputs for mode selection. **Open** reads the saved snapshot. Tree expansion choices last for this app session. **Refresh GitHub** fetches the latest default branch when requested.

GitHub import is a separate network operation. It requests the public tree and only supported dependency files from `api.github.com`, using blob IDs from the same tree. No account, clone, local checkout or code execution is involved. The importer reads up to 50 files, 16 MiB each and 64 MiB total. A truncated tree, linked dependency file, rate limit or failed download stops import. Retry later or scan a local checkout. Project-specific OSV approval remains separate. GitHub projects skip automatic monitoring, installed metadata and local source review.

## Scan a project

Desktop scans use an advisory source. The CLI and editor retain inventory-only operations. Existing inventory snapshots remain readable. Select **Scan…** in **Project** to prepare a new check.

The scanner skips top-level `examples`, `fixtures` and `dist-local` directories when inspecting a parent project. To inspect one of these directories, open it directly as a local folder. A manifest without a supported lockfile, a private source or an unverified registry can leave no eligible versions. If **Scan** is disabled, examine **File review** and select a folder containing the lockfile.

| Mode | What it checks | What leaves your device |
|---|---|---|
| **Offline OSV index** | Eligible packages against a previously imported advisory feed | Nothing |
| **OSV online** (default on desktop) | Public package versions you approve for this project | Approved ecosystem, package name and version, followed by returned advisory IDs for details |

**Local inventory alone cannot tell you that a project is safe.** Check coverage, source age, excluded packages and unresolved references before interpreting a result.

- **Overview** shows open findings, unchecked dependencies and recent history. Select a severity or workspace cell to filter **Fix first**.
- **View coverage** or **Inspect gaps** lists unchecked versions and reasons on Overview. Use **Manage feeds** for missing or stale data, **Go to OSV approval** to review pending versions, or **Retry scan** after a temporary failure. Opening the approval section does not authorize a request.
- **Dependencies** offers a searchable tree and graph. Use **⌘ K** or **Ctrl K** to search from the toolbar. Select a node to see its version and parent paths in **Risk inspector**.
- **Findings** groups advisory evidence. Use **Review fixes** to examine candidate versions and constraints. Make changes with your own package manager, then select **Rescan** and **Compare**.
- **Project** groups saved folders and GitHub repositories. Expand a project to see its dependency files by directory. Search by name, filename, package or advisory. **Copy totals** excludes project names and paths.
- **Reports** previews redacted Markdown and JSON. Choose optional relative paths, scoped review status or a saved comparison baseline. Select **Save report…** and choose a location outside the scanned folder. You can also generate a CycloneDX 1.6 inventory or compare a CycloneDX 1.6 or 1.7 build SBOM with the same artifact name.

- **Compare** shows before and after dependency paths, newly introduced routes and unknown parents. For local snapshots, **Preview a replacement lockfile** accepts a supported lockfile with the same filename from a different folder. Other dependency files must match the current snapshot. This compares inventory in memory. Use a fresh advisory scan to verify any fixes.

### Read the results

- **Unknown** means the scanner lacks a supported severity score or label. A CVE identifies an advisory. Its identifier alone supplies no score. For OSV, the scanner reads the first recorded severity and calculates the base score from CVSS 3.0, 3.1 or 4.0 vectors locally. A score of zero is **None**. Open a saved snapshot to recover scores from retained vectors without another request.
- **+** marks a lower bound. Select **Unchecked** and expand **Unresolved** or **Excluded**. A missing lockfile reference affects inventory coverage even when all approved queries succeeded. Review the corresponding manifest and lockfile together. An excluded origin needs provenance before it is eligible for public lookup.
- **KEV only** requires a local Known Exploited Vulnerabilities catalog. Load one in **Project → Local KEV catalog**. It stays in memory for the session. The filter checks the advisory ID and its aliases. A stale catalog is labeled.
- **Review fixes** shows a candidate only when the affected package, ecosystem and version interval support it. Check the parent constraints and rescan after updating. If a version remains locked or a check is incomplete, a missing match alone cannot verify remediation.

To compare installed npm packages with the lockfile, enable **Check installed npm versions locally** on the project screen before scanning. Expand **Installed npm metadata** in Overview. It checks expected package manifests under `node_modules`. A missing file applies only to the inspected location. The toggle stays active for rescans of the open project and resets when switching projects. Bulk refreshes skip installed metadata.

### Browse projects and copy a patch prompt

1. Click the project name in the top bar and choose a saved local folder or GitHub repository. **Findings** stays open when you switch. **Dependencies** keeps your Graph or Tree view. This reads a saved scan. Use **Project** in the sidebar to add projects or set up a first scan.
2. Select an affected package version. Open **Risk inspector** if it is collapsed. **Advisory details** lists the CVEs for that copy. Click a CVE to open its NVD page, or follow the OSV link for a finding without a CVE.
3. Expand **Preview AI prompt** to review the locally generated text. Use **Copy patch prompt** and paste it into your coding assistant. If copying is blocked, select the text in the preview and copy it manually.

### Copy one prompt for the whole project

On **Overview**, **Findings** or **Dependencies**, select **Preview** to inspect the draft or **Copy project patch prompt** to copy it in one click. The action appears when the scan has confirmed findings. It covers the selected scan across all workspaces, including findings hidden by filters. Each public package has one section with affected versions, scores when available and links to NVD or OSV.

- **VERIFY FIRST** marks a candidate that needs a fresh advisory and compatibility check.
- **HOLD** means a range blocks the fix, the evidence is incomplete, the recheck found advisories or no common fix was established.
- **RE-RESOLVE** means an affected parent could change the dependency path. Resolve the parent first and check the child again.

The draft asks your coding assistant to coordinate shared parents, keep incompatible version lines separate, regenerate the lockfile, test and rescan. Review the resulting changes before merging. A saved scan alone cannot guarantee a conflict-free upgrade.

The prompt uses confirmed public dependency evidence, CVE or advisory links, reported scores, safe parent constraints and checks to perform after editing. It flags partial coverage and unverified targets. No AI key or provider call is needed. Review the text before sharing it with another service.

### Review a package upgrade

1. Select **Findings → Review fixes**. The app groups advisories and CVE aliases by ecosystem and package. Each locked version has its own target, incoming constraints and dependency paths. A target is an estimate until verified.
2. Check the immediate parent and peer ranges. A pinned or incompatible range requires a compatible parent change. Unknown constraints or missing routes prevent a recommendation. The scanner never chooses an unverified parent release.
3. Review the exact target list. Select **Check targets with OSV** for a one-time check of this package, or **Check offline index** for an offline scan. No request runs when the screen opens. A complete response with no matching advisory and compatible constraints is required for **Recommended target**. Any match, including the original ID, blocks that recommendation. A timeout or partial response remains unverified.
4. The most recent package check stays in memory for up to 15 minutes. To request optional guidance, select **Explain upgrade with AI**, choose a provider, review **Preview payload**, then select **Send request**. Only a recommended version can appear as an upgrade candidate in that request. A blocked upgrade can be explained without suggesting an alternative version.
5. Confirm the target exists in your registry, check release notes, update the relevant parent or dependency with your own package manager, run tests and rescan. Use **Compare** to verify all affected paths. A target check alone never resolves a finding.

### Network preview on macOS

The screenshots below use simulated processes and addresses. You can follow these steps without opening a project.

#### 1. Start a private session

Open **Network** and choose **Start monitoring**. Review what the app can see. Select **Allow this session** to begin, or **Cancel** to leave monitoring off.

![The session permission screen lists the visible data, the 15-minute memory limit and the Allow this session and Cancel buttons.](docs/assets/guide/network-consent.png)

#### 2. Find the process sending data

Choose **Last 5 minutes** and sort by **Most sent**. Search by name, PID or IP address. Blue bars above the line show uploads. Green bars below show downloads. Compare the **Sent** and **Received** numbers across processes because each chart has its own scale.

![Network shows seven example processes sorted by bytes sent. Cloud Archive has the largest upload and Sync Studio shows regular activity.](docs/assets/guide/network-activity.png)

#### 3. Inspect the destination

Select **Sync Studio** in this example. The five blue bars show upload bursts roughly one minute apart. Under **Observed peers**, check the address, protocol and port. Here the peer is `192.0.2.10` over TCP port 443. A scheduled sync could explain the pattern. Expand **Activity table** for ten-second totals or press **Escape** to return to the list.

![Sync Studio sent 1.34 MiB and received 125 KiB. The detail view shows five bursts, a regular activity hint and the observed peer.](docs/assets/guide/network-details.png)

#### 4. Pause or end monitoring

**Pause** suspends sampling. **Resume** establishes a new baseline and excludes traffic during the pause. A dash means there were no comparable counters. Zero means the measured counters did not increase.

Choose **Stop and clear** to discard the session, including dismissed hints. While another tab is open, use the status bar to return to Network or stop monitoring. No network history is saved.

**Limits.** The preview samples socket counters about once per second for processes owned by the active macOS user. Helpers appear separately. Short connections can disappear between samples. Unconnected UDP, ambiguous addresses and counter resets can leave gaps. Process totals and observed peer totals may differ. The selected window uses ten-second buckets and shows the available span. IP addresses can belong to a proxy, VPN or shared service. The monitor cannot show message content, file names, request paths or HTTP response codes.

**Review hints.** Regular activity requires five separate upload bursts with similar timing. High upload volume requires at least 10 MiB in five minutes and at least ten times the received volume. A new destination was first seen after the baseline. Earlier evidence must still be available to make that claim. Backups and routine synchronization can trigger these hints. They do not diagnose malware. See [privacy and session boundaries](docs/PRIVACY.md#network-preview-in-12).

### Enable advisory checks

**Offline** — in **Settings → Offline advisory index**, enter the path to a trusted JSON or gzip feed. Select **Review file**, check its source, date, license, size and SHA-256 digest, then select **Import reviewed file**. Open the project in **Offline OSV index** mode. Feeds older than seven days are stale. The [feed format and limits](docs/SUPPORT.md#optional-local-evidence) describe the required envelope.

**Mixed projects** — repeat the import for each ecosystem. For example, import npm and RubyGems separately for a Rails app with a JavaScript frontend. The latest import for each ecosystem is active. In **Index history**, select **Remove npm** to review every saved npm generation. **Confirm removal** keeps other ecosystems and saved scans. **Delete index** clears every ecosystem.

In scan setup, review the public version counts and feed dates. **Manage feeds** opens Settings. Return to **Overview** to refresh the preview without losing the selected mode or installed-package option. Scan becomes available when at least one required feed is current. Missing or stale feeds leave partial coverage. The scanner never switches to online lookup automatically.

**Online** — select **OSV online** and press **Scan** after reviewing the listed versions. If **OSV approval required** appears, the local scan has finished but public queries are waiting for permission. Select **Review public lookups** in Overview. Check the exact ecosystem, name and version combinations for `https://api.osv.dev`. Choose **Approve and rescan** only if you agree to send those keys. Approval lasts 30 days and new keys need review. Revoke access in Settings or under **Project → Manage OSV approval**.

**AI settings** are independent of scans. Saving a DeepSeek or other provider key does not start a scan or approve an OSV lookup. Keys stay in memory by default. Set the provider, endpoint, model and key in Settings, then use **Save AI profile**. To persist a key explicitly, expand **Optional OS credential vault** and choose **Save session key to vault**. On restart, save the same provider, endpoint and model with an empty key, then choose **Load from vault**. Changing origin requires a new key. The session delete button and vault delete button have different scopes.

For optional assistance, select a confirmed public finding, open **Optional AI actions**, choose a configured provider and review the version, action and payload. **Send request** may incur provider charges. Cancel discards a late response. Scanner results stay independent of drafts.

### Review decisions, monitoring and dated evidence

- In **Findings**, select a specific workspace and locked version where available. Enter the decision owner, reason and expiry date. **Save local decision** writes to local SQLite. Review history, renew with the selected date, or revoke. Filter Findings by review state, including expired or revoked decisions. A decision leaves technical evidence unchanged.
- In **Settings**, enable monitoring for the open project. Two consecutive changed checks can refresh a project using its offline index. Online projects require manual review when inputs change. Daily OSV refresh requires separate opt-in, connectivity and valid approval. Enable **Also send system notifications** to request native alerts on this device. Notices contain only generic events and counts. The in-app copy stays available if the system blocks banners. **Mute all monitoring notices for this project** silences both channels without changing scans or other projects. Switching projects stops the previous monitor. File checks cover known inputs only. Use **Rescan** after adding new lockfiles.
- In **Project**, expand the KEV or EPSS section. **Download KEV once** reads the [official CISA repository](https://github.com/cisagov/kev-data). **Download EPSS once** reads the [FIRST daily score file](https://www.first.org/epss/data.html). The downloads send no package names or CVE lists. They require a separate click each time.
- Import a local FIRST EPSS JSON response under **Project → Local EPSS forecast**. Findings displays the highest reported probability across CVE aliases separately from severity. An unavailable prediction is distinct from zero. Catalogs older than seven days are marked stale. Future dates are rejected.

The scanner reads dependency files as data. It does not install packages, run project scripts or edit the target. Private registries, local paths, Git sources and unverified origins are excluded from public lookups. Optional **Review local usage** reads JS/TS files only when requested. A static reference does not prove execution, exposure or compromise.

## CLI guide

Set `REPO` to the folder you want to inspect. Keep reports, databases and policy files outside that folder. The example below creates a temporary output directory. Use a persistent directory instead if you want to keep your history across restarts.

```sh
REPO="$HOME/projects/my-app"
OUT="$(mktemp -d)"
echo "$OUT"

philon-radar discover --path "$REPO" --format human
philon-radar scan --path "$REPO" --mode local-only --format human
philon-radar explain --path "$REPO" --package lodash --format human
philon-radar scan --path "$REPO" --db "$OUT/history.sqlite3" --format json > "$OUT/scan.json"
```

Replace `lodash` with a package in your project. Add `--check-installed` to a scan to inspect supported npm installation metadata. For an explicit JS/TS source review, run `philon-radar usage --path "$REPO" --package lodash`.

### Save and compare snapshots

Repeat the JSON scan after updating dependencies. Keep the same project path, database and scan mode. Save the second response under a new filename.

```sh
philon-radar scan --path "$REPO" --db "$OUT/history.sqlite3" --format json > "$OUT/after.json"
philon-radar projects --db "$OUT/history.sqlite3" --format human
```

Read the top-level `scanId` from each JSON file and substitute those values below. An inventory-only comparison stays unverified. To verify advisory changes, capture both scans with a matching advisory source.

```sh
philon-radar compare --db "$OUT/history.sqlite3" --from BEFORE_ID --to AFTER_ID --format human
```

### Check advisories online

Generate a one-time OSV policy outside the scanned repository. Inspect the exact versions, remove entries you do not want to send and change `revoked` from `true` to `false` only after review. Keep the generated project key and destination unchanged.

```sh
philon-radar consent-preview --path "$REPO" > "$OUT/osv-policy.json"
# Review the file before the next command.
philon-radar scan --path "$REPO" --mode online --consent-file "$OUT/osv-policy.json" --db "$OUT/history.sqlite3" --format json > "$OUT/checked.json"
```

Only approved public package versions and returned advisory IDs go to OSV. Unapproved versions remain unchecked. Removing or revoking the policy blocks further requests. A local history database enables a 24-hour cache. Pass `--refresh` to request fresh evidence. The desktop uses the cache for a prepared scan. **Rescan** and target checks request fresh data.

### Check advisories offline

Set `FEED` to your feed file and replace `VERIFIED_SHA256` with the digest you verified against a trusted source. Use separate SQLite files for the index and scan history.

```sh
FEED="$HOME/Downloads/osv-npm.json.gz"
philon-radar index preview --db "$OUT/osv.db" --input "$FEED"
philon-radar index import --db "$OUT/osv.db" --input "$FEED" --sha256 VERIFIED_SHA256
philon-radar index status --db "$OUT/osv.db"
philon-radar scan --path "$REPO" --mode offline-index --index "$OUT/osv.db" \
  --db "$OUT/history.sqlite3" --format json > "$OUT/checked.json"
```

Offline scans use the imported index or recorded responses without an online fallback. No external feed is bundled.

### Export reports and run CI

Raw scan JSON can include internal names and relative paths. Keep it private. Review portable reports before sharing them.

```sh
philon-radar export --input "$OUT/scan.json" --scanned-root "$REPO" \
  --output "$OUT/report.md" --report-format markdown
philon-radar export --input "$OUT/scan.json" --scanned-root "$REPO" \
  --output "$OUT/report.json" --report-format json
philon-radar sbom --input "$OUT/scan.json" --artifact build-1 > "$OUT/dependencies.cdx.json"
philon-radar ci --input "$OUT/checked.json" > "$OUT/results.sarif"
```

The CI command uses the advisory scan from the previous section. Add `--policy` for an owner-controlled severity threshold and `--baseline` for a new-findings-only review. See the [CI guide](docs/CI.md) for policy examples and exception handling.

To check which versions in a build differ from the lockfile, use a separate CycloneDX 1.6 or 1.7 JSON file from your build. Match the artifact name to `metadata.component.name`.

```sh
philon-radar sbom --input "$OUT/scan.json" --artifact build-1 --build "$OUT/build.cdx.json"
```

Review `onlyInBuild` and `onlyInLock` locally. Check `unresolved` and `graphComplete` before drawing conclusions. Missing dependency lists leave the graph incomplete. The [supported profile](docs/SUPPORT.md#build-evidence) compares inventory only. A listed package may never run.

| Exit | Meaning |
|---|---|
| `0` | Requested work completed. Findings alone do not fail a scan. |
| `1` | Invalid input or a fatal error |
| `2` | A complete evaluation failed an explicit CI policy. |
| `3` | Coverage is incomplete or the comparison is unverified. Inventory-only CI also returns this code. |
| `130` | Operation canceled |

## Supported formats

| Ecosystem | Main inputs |
|---|---|
| JavaScript and TypeScript | npm `package-lock.json` v2/v3, pnpm `pnpm-lock.yaml` 9.0, Yarn Classic and modern `yarn.lock` |
| Ruby and PHP | `Gemfile.lock`, `composer.lock` and `composer.json` |
| Python and Rust | `pylock.toml`, `pylock.NAME.toml`, `uv.lock`, `poetry.lock`, `pyproject.toml`, `Cargo.lock` and `Cargo.toml` |
| Go | `go.mod`, `go.work`, `go.sum` and an optional saved build list |
| JVM and .NET | Maven `pom.xml`, Gradle `gradle.lockfile`, NuGet `packages.lock.json` and optional restore assets |
| Dart and Flutter | `pubspec.lock`, `pubspec.yaml` and an optional saved dependency graph |

For [Python pylock 1.0](docs/SUPPORT.md#python-pylock-10), scan the folder containing the lock. A name-only dependency links to its package when exactly one entry matches in that file. Missing dependency lists and ambiguous versions leave gaps. The scanner includes all locked environments without choosing which one runs.

Some formats contain only requested versions, checksums or a flat list of packages. The scanner flags missing evidence and leaves uncertain paths unresolved. See [format support](docs/SUPPORT.md) and [feature availability by interface](docs/PARITY.md).

## Troubleshooting

| Symptom | What to check |
|---|---|
| `philon-radar: command not found` | Check your `PATH` or run `./target/release/philon-radar` from the checkout. |
| No visible progress | Check for **Scan finished** and its timestamp. If you see **Saved snapshot**, select **Rescan**. Run the native application to access project files. |
| No dependencies or missing paths | Run `discover` on the repository root. Check the lockfile format, access permissions and scan issues. |
| No advisories checked | Check the scan mode. Verify the index ecosystem and age, or review the project's public keys. A package name alone does not establish a public source. |
| The editor cannot scan | Open a trusted local folder and install the VSIX for your host architecture. |
| Export fails | Choose a new filename outside the scanned project. Existing reports are protected unless you pass `--overwrite`. |

To update, verify the replacement package, close the running app and replace the old installation. There is no automatic updater. Back up saved history before downgrading. See [delivery and rollback](docs/DELIVERY.md).

## Development

Run these checks from the repository root after installing the prerequisites. Build the CLI before running editor integration tests.

```sh
pnpm install --frozen-lockfile
cargo build --locked -p philon-radar-cli
cargo test --locked --workspace
pnpm check:contracts
pnpm typecheck
pnpm lint
pnpm test:js
pnpm build:web
node tools/flow.mjs check
```

[Contributing](CONTRIBUTING.md) · [Privacy](docs/PRIVACY.md) · [Security policy](SECURITY.md) · [Release status](docs/RELEASE-MATRIX.md) · [Quality and performance](docs/QUALITY.md)

## Credits and license

Created by [Phil On](https://philon.net). [Support on Ko-fi](https://ko-fi.com/philon1988) is voluntary. All scanner features are free.

The project uses [Apache-2.0](LICENSE). See the [copyright notice](NOTICE) and [release checklist](docs/STATUS.md) for remaining distribution and branding checks. Third-party packages retain their own licenses. See the [advisory source notes](docs/SOURCES.md) for data providers and coverage.
