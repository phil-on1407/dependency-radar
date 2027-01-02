# Build order

Execute in numeric order. The active receipt or first missing receipt determines the next prompt. See [Start here](../START-HERE.md).


## 01 · Foundation and first working example

- [01 · Bootstrap the shared workspace](01-workspace.md)
- [02 · Define the scan protocol](02-scan-protocol.md)
- [03 · Load the four offline scenarios](03-offline-cases.md)
- [04 · Read npm v3 and preserve physical copies](04-npm-v3.md)
- [05 · Ship a runnable sample CLI](05-sample-cli.md)
- [06 · Build the design system and window shell](06-design-foundation.md)
- [07 · Deliver the first end-to-end demo](07-desktop-demo.md)

## 02 · Repository scanning and data quality

- [08 · Bound repository discovery](08-discovery.md)
- [09 · Complete npm v2/v3 resolution](09-npm-resolution.md)
- [10 · Check installed package drift](10-local-drift.md)
- [11 · Persist projects and atomic snapshots](11-storage.md)
- [12 · Build the local scan and consent workflow](12-scan-modes.md)

## 03 · Vulnerability intelligence

- [13 · Implement OSV batch lookups](13-osv-batch.md)
- [14 · Resolve records and normalize advisory identity](14-advisory-details.md)
- [15 · Add freshness, cache and manual refresh](15-cache.md)
- [16 · Enrich with CISA KEV and FIRST EPSS](16-prioritization.md)
- [17 · Complete the real CLI and source status](17-production-cli.md)

## 04 · Desktop workflows and upgrade verification

- [18 · Create Projects and Overview](18-projects.md)
- [19 · Build the dependency explorer](19-dependency-tree.md)
- [20 · Add a focused dependency graph](20-why-installed.md)
- [21 · Build Findings and Risk Inspector](21-risk-inspector.md)
- [22 · Implement the upgrade planner](22-upgrade-planner.md)
- [23 · Compare real scans and verify fixes](23-compare.md)
- [24 · Add local risk review decisions](24-review-decisions.md)
- [25 · Export portable JSON and Markdown](25-report-export.md)
- [26 · Watch open projects and new advisories](26-monitor.md)
- [27 · Finish settings, privacy and Credits](27-credits.md)

## 05 · Desktop beta readiness

- [28 · Run usability and accessibility review](28-usability.md)
- [29 · Harden the scanner and measure performance](29-hardening.md)
- [30 · Package desktop and CLI beta builds](30-desktop-packages.md)
- [31 · Evaluate the no-account beta](31-beta-gate.md)

## 06 · Optional AI with user-owned keys

- [32 · Create the AI boundary and secret storage](32-ai-credentials.md)
- [33 · Add OpenAI and Anthropic adapters](33-ai-native.md)
- [34 · Support DeepSeek, OpenRouter and compatible endpoints](34-ai-compatible.md)
- [35 · Add Gemini and local inference profiles](35-ai-more.md)
- [36 · Deliver grounded AI actions](36-ai-actions.md)

## 07 · VS Code and Cursor

- [37 · Build the editor transport](37-editor-bridge.md)
- [38 · Create editor views and commands](38-editor-views.md)
- [39 · Package and check VSIX distributions](39-vsix.md)

## 08 · Additional ecosystems

- [40 · Support RubyGems and Rails](40-ruby.md)
- [41 · Support pnpm workspaces](41-pnpm.md)
- [42 · Support Yarn Classic and modern Yarn](42-yarn.md)
- [43 · Support Composer](43-composer.md)
- [44 · Support Python with uv and Poetry](44-python.md)
- [45 · Support Cargo](45-cargo.md)
- [46 · Support Go modules](46-go.md)
- [47 · Support JVM Maven and Gradle](47-jvm.md)
- [48 · Support .NET NuGet](48-nuget.md)
- [49 · Support Flutter and Dart](49-pub.md)

## 09 · Offline use, automation and portfolio

- [50 · Build an offline advisory index](50-offline-index.md)
- [51 · Add SBOM import and export](51-sbom.md)
- [52 · Add optional local usage evidence](52-usage-evidence.md)
- [53 · Export SARIF and enforce a CI policy](53-ci.md)
- [54 · Build the multi-project dashboard](54-portfolio.md)

## 10 · Final checks and packaging

- [55 · Check feature parity and handoff recovery](55-parity.md)
- [56 · Prepare the release candidate](56-release-candidate.md)

## 11 · Post-release improvements

- [57 · Scan mixed ecosystems with local OSV feeds](57-offline-ecosystems.md)
- [58 · Manage individual feeds, scan offline in the editor and recover incomplete coverage](58-offline-workflows.md)
- [59 · Verify and release Dependency Radar v1.1](59-release.md)
- [60 · Plan opt-in application network monitoring](60-network-plan.md)
- [61 · Implement the macOS Network preview for 1.2](61-network.md)
- [62 · Verify and release Dependency Radar v1.2](62-release.md)
- [63 · Compare CycloneDX 1.7 build inventories locally](63-cyclonedx-17.md)
- [64 · Scan Python pylock inventories and dependency references](64-pylock.md)
