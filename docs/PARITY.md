# Feature and handoff review

See the [build 9 status and open work](STATUS.md) for counts, hosted CI results and the distinction between implementation and release readiness.

Each row links the assignment and its evidence record including implementation files, checks and limitations. W means working within the documented profile. P means partial, U unverified and – unsupported or outside this surface. A working shared reader does not certify every native host. The editor was exercised on macOS using an isolated VS Code development host. No Cursor installation was available.

| Step | Feature | Desktop | CLI | VS Code | Cursor | Verification boundary |
|---|---|---|---|---|---|
| [01](../prompts/01-workspace.md) | Bootstrap the shared workspace | W | W | W | U | Core version, desktop bridge and editor handshake · [evidence](../context/progress/01.json) |
| [02](../prompts/02-scan-protocol.md) | Define the scan protocol | W | W | W | U | Protocol v1. Editor consumes the scan subset · [evidence](../context/progress/02.json) |
| [03](../prompts/03-offline-cases.md) | Load the four offline scenarios | – | W | – | U | CLI and test harness only · [evidence](../context/progress/03.json) |
| [04](../prompts/04-npm-v3.md) | Read npm v3 and preserve physical copies | W | W | W | U | Same npm parser · [evidence](../context/progress/04.json) |
| [05](../prompts/05-sample-cli.md) | Ship a runnable sample CLI | – | W | – | U | Explicit CLI diagnostics and isolated parity tests only · [evidence](../context/progress/05.json) |
| [06](../prompts/06-design-foundation.md) | Build the design system and window shell | W | – | – | U | Shared UI tests and review captures · [evidence](../context/progress/06.json) |
| [07](../prompts/07-desktop-demo.md) | Deliver the first end-to-end demo | – | W | – | U | Historical desktop demo retired. Integration tests cover stored scans · [evidence](../context/progress/07.json) |
| [08](../prompts/08-discovery.md) | Bound repository discovery | W | W | W | U | Discovery boundary tests · [evidence](../context/progress/08.json) |
| [09](../prompts/09-npm-resolution.md) | Complete npm v2/v3 resolution | W | W | P | U | npm_resolution. Editor inventory view is narrower · [evidence](../context/progress/09.json) |
| [10](../prompts/10-local-drift.md) | Check installed package drift | W | W | – | U | Optional npm metadata on desktop and CLI · [evidence](../context/progress/10.json) |
| [11](../prompts/11-storage.md) | Persist projects and atomic snapshots | W | W | – | U | SQLite migration and restart tests · [evidence](../context/progress/11.json) |
| [12](../prompts/12-scan-modes.md) | Build the local scan and consent workflow | W | W | P | U | Choose OSV online or offline after Add. CLI and editor still support inventory-only scans · [evidence](../context/progress/12.json) |
| [13](../prompts/13-osv-batch.md) | Implement OSV batch lookups | W | W | P | U | Approved OSV lookups on desktop and CLI. One-time editor selection. Replay and live CLI smoke · [evidence](../context/progress/13.json) |
| [14](../prompts/14-advisory-details.md) | Resolve records and normalize advisory identity | P | P | P | U | Shared OSV detail parsing, CVSS and alias handling. No universal advisory merge across feeds · [evidence](../context/progress/14.json) |
| [15](../prompts/15-cache.md) | Add freshness, cache and manual refresh | W | W | – | U | Project-scoped 24-hour cache, explicit refresh and last-known evidence. Editor uses one-time approvals · [evidence](../context/progress/15.json) |
| [16](../prompts/16-prioritization.md) | Enrich with CISA KEV and FIRST EPSS | W | P | – | U | Session imports and opt-in full CISA KEV and FIRST daily EPSS downloads. Scoring remains separate from severity · [evidence](../context/progress/16.json) |
| [17](../prompts/17-production-cli.md) | Complete the real CLI and source status | P | W | P | U | CLI local, indexed, supplied responses and approved live OSV lookups · [evidence](../context/progress/17.json) |
| [18](../prompts/18-projects.md) | Create Projects and Overview | W | W | – | U | Separate Add and Scan actions, saved snapshots, filters and session tree state · [evidence](../context/progress/18.json) |
| [19](../prompts/19-dependency-tree.md) | Build the dependency explorer | W | W | P | U | Tree adapter and explain. Editor locks grouped where locators carry file IDs · [evidence](../context/progress/19.json) |
| [20](../prompts/20-why-installed.md) | Add a focused dependency graph | W | W | P | U | Why installed graph and CLI paths. Editor shows selected locator · [evidence](../context/progress/20.json) |
| [21](../prompts/21-risk-inspector.md) | Build Findings and Risk Inspector | W | W | P | U | Findings inspector and typed scan fields · [evidence](../context/progress/21.json) |
| [22](../prompts/22-upgrade-planner.md) | Implement the upgrade planner | P | W | – | U | Package-wide ranges, parent checks and explicit target rechecks on desktop. CLI uses supplied evidence. No registry installation or automatic update · [evidence](../context/progress/22.json) |
| [23](../prompts/23-compare.md) | Compare real scans and verify fixes | W | W | P | U | Saved before/after paths and parent summaries. Desktop replacement inventory diff is read-only. Editor compares inventories · [evidence](../context/progress/23.json) |
| [24](../prompts/24-review-decisions.md) | Add local risk review decisions | W | P | – | U | SQLite decisions, scoped filters, current policy in Compare, opt-in export without owner or reason · [evidence](../context/progress/24.json) |
| [25](../prompts/25-report-export.md) | Export portable JSON and Markdown | W | W | – | U | Native desktop preview and atomic save. Optional decisions and comparison on desktop. CLI file export · [evidence](../context/progress/25.json) |
| [26](../prompts/26-monitor.md) | Watch open projects and new advisories | W | – | – | U | Open-project polling, approved daily OSV refresh, private native notifications and in-app fallback. Actual OS banner delivery pending · [evidence](../context/progress/26.json) |
| [27](../prompts/27-credits.md) | Finish settings, privacy and Credits | P | W | P | U | Project controls, session profile storage and credit links · [evidence](../context/progress/27.json) |
| [28](../prompts/28-usability.md) | Run usability and accessibility review | P | – | P | U | Keyboard and viewport tests. Assistive technology pending · [evidence](../context/progress/28.json) |
| [29](../prompts/29-hardening.md) | Harden the scanner and measure performance | P | P | – | U | Bounded reader and 5,000-node performance tests · [evidence](../context/progress/29.json) |
| [30](../prompts/30-desktop-packages.md) | Package desktop and CLI beta builds | P | W | – | U | Native arm64 packaging only · [evidence](../context/progress/30.json) |
| [31](../prompts/31-beta-gate.md) | Evaluate the no-account beta | P | P | P | U | Private candidate. No external beta or public release approval · [evidence](../context/progress/31.json) |
| [32](../prompts/32-ai-credentials.md) | Create the AI boundary and secret storage | P | – | P | U | Session store, explicit OS vault transfers and mock tests. Native vault tests pending · [evidence](../context/progress/32.json) |
| [33](../prompts/33-ai-native.md) | Add OpenAI and Anthropic adapters | P | – | – | U | OpenAI and Anthropic fake transport only · [evidence](../context/progress/33.json) |
| [34](../prompts/34-ai-compatible.md) | Support DeepSeek, OpenRouter and compatible endpoints | P | – | – | U | DeepSeek, OpenRouter and compatible profile tests · [evidence](../context/progress/34.json) |
| [35](../prompts/35-ai-more.md) | Add Gemini and local inference profiles | P | – | – | U | Gemini and loopback adapter tests · [evidence](../context/progress/35.json) |
| [36](../prompts/36-ai-actions.md) | Deliver grounded AI actions | P | – | – | U | Seven actions linked to public snapshot evidence. Hosted generation unverified · [evidence](../context/progress/36.json) |
| [37](../prompts/37-editor-bridge.md) | Build the editor transport | – | W | W | U | Trusted bundled CLI with platform-specific tests, bounded private stdin and cancellation · [evidence](../context/progress/37.json) |
| [38](../prompts/38-editor-views.md) | Create editor views and commands | – | – | P | U | Trusted online scan selection, editor SecretStorage and approved risk explanation. Host checks pending · [evidence](../context/progress/38.json) |
| [39](../prompts/39-vsix.md) | Package and check VSIX distributions | – | – | P | U | VS Code macOS arm64 isolated installation, activation and removal. Other platforms pending · [evidence](../context/progress/39.json) |
| [40](../prompts/40-ruby.md) | Support RubyGems and Rails | W | W | P | U | Ruby lockfile tests. No Gemfile evaluation · [evidence](../context/progress/40.json) |
| [41](../prompts/41-pnpm.md) | Support pnpm workspaces | W | W | W | U | pnpm v9 plus native and editor fixture scan · [evidence](../context/progress/41.json) |
| [42](../prompts/42-yarn.md) | Support Yarn Classic and modern Yarn | W | W | P | U | Yarn v1 and modern metadata. No PnP execution · [evidence](../context/progress/42.json) |
| [43](../prompts/43-composer.md) | Support Composer | W | W | P | U | Composer profile. Ambiguous providers remain unknown · [evidence](../context/progress/43.json) |
| [44](../prompts/44-python.md) | Support Python with uv and Poetry | W | W | P | U | uv and Poetry. No environment evaluation · [evidence](../context/progress/44.json) |
| [45](../prompts/45-cargo.md) | Support Cargo | W | W | P | U | Cargo. Feature activation unknown · [evidence](../context/progress/45.json) |
| [46](../prompts/46-go.md) | Support Go modules | P | P | P | U | Nested workspace members and replacements. Per-module lists without a full solver · [evidence](../context/progress/46.json) |
| [47](../prompts/47-jvm.md) | Support JVM Maven and Gradle | P | P | P | U | Maven declarations and Gradle inventory. Saved graph needed · [evidence](../context/progress/47.json) |
| [48](../prompts/48-nuget.md) | Support .NET NuGet | W | W | P | U | NuGet locks. Explicit restore assets command only in CLI · [evidence](../context/progress/48.json) |
| [49](../prompts/49-pub.md) | Support Flutter and Dart | W | W | P | U | Dart inventory. Optional saved graph · [evidence](../context/progress/49.json) |
| [50](../prompts/50-offline-index.md) | Build an offline advisory index | W | W | P | U | [Multiple ecosystems](../context/progress/57.json) and [individual removal](../context/progress/58.json). VS Code reads an existing index selected for one scan. No editor import. |
| [51](../prompts/51-sbom.md) | Add SBOM import and export | W | W | – | U | CycloneDX JSON 1.6 export and [1.6/1.7 comparison](SUPPORT.md#build-evidence) · [evidence](../context/progress/51.json) |
| [52](../prompts/52-usage-evidence.md) | Add optional local usage evidence | W | W | – | U | Explicit syntactic JS/TS review. No reachability claim · [evidence](../context/progress/52.json) |
| [53](../prompts/53-ci.md) | Export SARIF and enforce a CI policy | – | W | – | U | Local SARIF and owner policy · [evidence](../context/progress/53.json) |
| [54](../prompts/54-portfolio.md) | Build the multi-project dashboard | W | – | – | U | Project tree, GitHub URL import, local KEV and EPSS, bounded refresh · [evidence](../context/progress/54.json) |
| [55](../prompts/55-parity.md) | Check feature parity and handoff recovery | W | W | P | U | Isolated source transfer and interruption rehearsal · [evidence](../context/progress/55.json) |
| [56](../prompts/56-release-candidate.md) | Prepare the release candidate | P | P | P | U | See release matrix for actual host and blockers · [evidence](../context/progress/56.json) |
| [64](../prompts/64-pylock.md) | Scan Python pylock 1.0 | W | W | P | U | Shared inventory and graph, CLI offline match, desktop replacement and editor bridge tests. Native editor UI pending · [evidence](../context/progress/64.json) |

## Project-only desktop update

Desktop scans, trends and comparisons use the selected local project and its SQLite history. No demo command is registered in the desktop app. Historic A–D checks are isolated CLI or test evidence. The editor compares two in-memory inventories. Desktop history supports advisory comparison. Real scans use ordered protocol v1 progress channels and retain the measured file checksums. Inventory results are available before advisory consent.

See the [post-plan audit](../PROJECT_AUDIT.md) for regression cases and outstanding verification. The ledger records work performed on each prompt. Completion of a receipt does not imply full feature parity or release approval.

## Recovery drill

On macOS arm64 a fresh temporary source copy included tracked and untracked project files, excluded ignored build products and preserved the original ledger. `node tools/flow.mjs check` reported 54 completed and `node tools/flow.mjs next` recovered active step 55 and its checkpoint. `node tools/test-flow.mjs` verified ordering, interruption, mirror mismatch, gap rejection and completion in a second disposable copy. A clean `cargo build --locked --offline -p philon-radar-cli` and the eight mixed-format engine tests passed there. Dependency caches were available. This was a source transfer, not a remote checkout of unpublished work.

## UI evidence

A production web build with synthetic bridge data was exercised in Chrome on macOS. Keyboard Enter opened Portfolio and expanded the parent chain. Filtering by the shared CVE returned two projects. The 800 × 600 dark, 1280 × 800 light and 1440 × 900 dark captures in `.local-review/step-54` had no horizontal overflow. Native screen reader, scaling and Cursor sign-off remain pending. Sample journeys use isolated data. Real comparisons use project history and never claim a fix from an inventory-only scan.
