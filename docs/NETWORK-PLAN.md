# Network tab proposal

Original proposal · 2026-12-31 · Desktop · Separate from v1.1

The [step 61 record](../context/progress/61.json) tracks the macOS 1.2 preview. See [usage and limitations](../README.md#network-preview-on-macos) for the implemented scope. The rest of this document records the original plan.

## What a developer can learn

The first milestone answers “Which app exchanged data, with which peer, when, and how much?” Start with macOS on Apple silicon. Use a local, explicit session that works without a project, account, key, admin access or cloud service. Only offer fields that survive a platform feasibility test. The proposed target is a macOS preview after v1.1. No release number is reserved.

| Question | First milestone | Limits and next source |
|---|---|---|
| Which app was active? | Process name and PID, grouped by verified app identity when available | Shared helpers, system brokers and ambiguous ownership stay separate. A browser process does not identify a tab or page. |
| Where did it connect? | Remote IP, port, TCP or UDP, local time and peer scope | Separate loopback, local network, public address and unknown. A proxy or VPN may be the observed peer. Show a hostname only with a trustworthy association and provenance. Never infer a company from a shared IP. |
| How much was sent? | Observed upload and download deltas, per-app totals and a five-minute activity chart | Per-peer totals need peer counters. Never split an application total across destinations. Leave missing counters unavailable. Transport bytes differ from file sizes and HTTP bodies. |
| What was sent? | Indications such as regular transfers or a large upload | A socket cannot prove a file, clipboard, message, credential or user action was transmitted. An encrypted request path, method, status and body are unavailable from these counters. |
| Did the app call a specific API? | Unknown in the passive view | A subsequent developer feature can import explicit, redacted request summaries from an app the user controls. |

The reference screens inform the list, traffic marks and details. They provide no evidence of malware or data theft. Keep observations separate from vulnerability severity, findings, upgrade suggestions and AI.

## Two screens and a session

1. **Network** appears in the desktop rail near **Project**, independent of project selection. The initial view explains local collection, retention, supported fields and visibility limits. **Start monitoring** asks for session consent. Navigating to the tab, scanning a repository and launching at login never start a session.
2. **Applications** shows the number of apps with measured activity in the chosen window, the number with review hints and a coverage indicator. Show one row per app with a local icon or fallback, name, upload/download chart, sent and received totals, and top observed peer. Search locally by name or address. Sort by bytes sent, received or last observed. Default to five minutes with one- and fifteen-minute choices. Show the actual observation duration when shorter.
3. **App details** opens on click or Enter. List known helpers, peer addresses, observation time, traffic direction and protocol. Show a timeline of observed changes labeled **First seen**, **Sent**, **Received** and **Last seen**. A missing sample is a gap. A socket disappearing from a sample does not prove closure. Only show DNS, connect, TLS and request events from a source that actually supplies those events.
4. **Review hints** explain the measured threshold, sample size, time window and a plausible ordinary use. Let the developer dismiss a hint for the session. Keep the evidence visible. There is no blocking control in this phase.
5. **Stop and clear** cancels the worker, closes its handles and discards session data. **Pause** stops sampling, keeps the session buffer and inserts a gap. **Resume** starts a new baseline. Show an active indicator and Stop action across the app. Stop on window close, loss of the active user session, revocation or app exit. No persistent background agent.

Use the existing English interface, light and dark themes, visible keyboard focus and table alternatives to charts. Restore the selected row and time window on Back or Escape. At compact widths use a single pane. Preserve focus and scroll position while samples arrive. Display distinct states for off, starting, warming up, running, paused, partial, unsupported, permission denied, interrupted and no observed transfers. Never convert missing access into a clean result.

## Platform decision

**Trial on macOS first.** The local macOS 15.7.7 manual describes TCP and UDP observations, numeric addresses, process summaries and CSV sampling. See [nettop(1)](https://keith.github.io/xcode-man-pages/nettop.1.html). Probe the installed system tool in an isolated test profile using known traffic generators and a local fixture server. Use a fixed executable path, numeric mode without name resolution, a restricted field set, bounded input, a controlled locale and no shell. No flags or paths come from a project. Validate the output on every supported OS version. The tool is a candidate until this test passes.

| Trial result | Product decision |
|---|---|
| App identity, per-peer counters and peer addresses reconcile | Enable app and destination charts for supported protocols. |
| App counters work but peer counters do not | Show app totals with a separate list of observed peers. Disable per-peer byte rankings. |
| Only endpoints are reliable | Offer a clearly labeled connection list, with no bandwidth or volume hints. Revisit deployment before announcing live throughput. |
| Access is denied or process ownership cannot be isolated | Stop collection, display the reason and keep the scanner working. Never prompt for unrestricted administrator privileges. |

For broader macOS visibility, evaluate an Apple Network Extension only after measuring the gap. A directly distributed content filter needs the appropriate system extension packaging, entitlements, signing and approval. The current ad hoc build cannot be treated as ready for this route. Apple's [deployment table](https://developer.apple.com/documentation/technotes/tn3134-network-extension-provider-deployment) and [hostname documentation](https://developer.apple.com/documentation/networkextension/nefiltersocketflow/remotehostname) explain the boundary. The [outbound](https://developer.apple.com/documentation/networkextension/nefilterreport/bytesoutboundcount) and [inbound](https://developer.apple.com/documentation/networkextension/nefilterreport/bytesinboundcount) counts in NEFilterReport are nonzero only on flow closure. They cannot drive a live chart alone.

For Windows, evaluate [GetExtendedTcpTable](https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-getextendedtcptable) for owner and endpoint attribution, then independently validate a byte source. Test IPv6 and UDP separately. For Linux, evaluate [socket diagnostics](https://man7.org/linux/man-pages/man7/sock_diag.7.html) and permitted [process descriptor mappings](https://man7.org/linux/man-pages/man5/proc_pid_fd.5.html). Test namespaces, containers and restricted visibility. Each adapter declares capabilities independently. No platform inherits another platform's verification.

## Engineering plan

| Area | Proposed change and verification |
|---|---|
| Rust collector | Add a desktop-only module under `apps/desktop/src-tauri/src/network/`. One worker owns the collector and a bounded in-memory buffer. Keep project scan cancellation and network monitoring independent. Start with one platform adapter and synthetic replay. |
| Session control | Register narrow Tauri commands for capabilities, start, pause, resume and stop. Validate the main window, explicit consent and current session ID in Rust. Use one IPC channel with sequence numbers. Drop older or late batches, including after a session restart. No permission for the WebView to run commands or open arbitrary files. |
| Evidence | Separate process identity from connection identity. Prefer a verified bundle and process start marker. Include transport, local and remote endpoints and a flow identifier when available. Handle PID reuse, duplicate observations, VPN tunnels and missing ownership. Do not add process totals to socket totals. |
| Counters | Sample about once per second and batch UI updates once per second. Use monotonic time for intervals and wall time for labels. Treat the first cumulative reading, counter reset, sleep and resume as baselines. Add only positive deltas for the same identity. Preserve a measured zero separately from an unknown value. |
| Memory | Keep at most 15 minutes of app activity in memory. Aggregate older samples into ten-second buckets. Cap peers, flows, IPC bytes and chart rows. On overflow record dropped counts and mark totals as lower bounds. Prototype budgets are 50 MiB additional memory and 3% average CPU on the reference Mac under a documented load. |
| React | Add a separate navigation item in `apps/desktop/src/App.tsx`, a typed desktop bridge and a Network view under `apps/desktop/src/views/`. Render compact charts locally. Keep the dependency graph and existing Project monitor unchanged. Do not change scanner protocol v1. |

### Proposed hint rules

- **Regular activity** requires at least five separate upload bursts to the same observed peer with four measurable gaps, median interval of at least ten seconds and every gap within 15% of that median. Ignore gaps caused by missing samples. Collapse continuous activity into one burst. Show the intervals and mention sync or keep-alives. Never label bursts as HTTP requests.
- **High upload volume** requires at least 10 MiB sent in five minutes and at least ten times the received volume. Require both counters and complete sampling for the window. Report the measured sizes. Backups, video calls and file sync can all trigger it.
- **First seen in this session** is a local observation, never a reputation rating. Suppress the label for the initial baseline. Omit signature claims until an independent local signature check exists.

These thresholds are test inputs for calibration. Review false positives with repeatable backup, video, browsing, idle and synchronization cases before enabling hints by default.

## Privacy and request details

The existing [product](PRODUCT.md) and [privacy](PRIVACY.md) rules cover repository scans. The proposed session needs its own scoped consent before implementation. No device-wide file inventory, automatic monitoring, remote DNS lookup, IP enrichment, telemetry, shell history, command lines, packet payloads or secrets. Restrict results to the current user's visible processes. Treat names and endpoints as sensitive. Keep them out of logs, SQLite, saved scans, assistant prompts, reports and crash diagnostics. Use redacted synthetic fixtures only.

[TLS protects application data](https://www.rfc-editor.org/rfc/rfc8446.html#section-5.2). For developers who need the second reference's request table, define a separate opt-in local import from their own application. Accept only a timestamp, method, pre-redacted route template, response status, duration and sizes. Reject unknown fields, query strings, fragments, raw URLs, identifiers, request or response bodies, cookies, credentials and headers. Preview before display. Attribute the source and keep the record separate from socket evidence. Never infer a one-to-one correlation from time alone. No proxy installation, certificate replacement, decryption, traffic modification or blocking.

## Delivery order and acceptance

Estimates assume one engineer and an existing local development environment. Re-estimate after the first milestone. The optional signed system extension, other OS ports and app-supplied request import are separate work.

| Stage | Estimate | Exit criterion |
|---|---|---|
| 1. Feasibility | 1–2 days | Document visible fields and privileges per OS build using synthetic TCP, UDP, IPv4 and IPv6 transfers. Compare long transfers with a same-layer reference under a proposed 5% tolerance. Quantify missed short connections. Choose a capability tier. |
| 2. Collector and privacy | 2–3 days | Deterministic replay covers restarts, reused PIDs, unknown owners, shared sockets, reset counters and sleep. Denied consent starts no worker. Stop clears data and ignores late events. |
| 3. Two desktop views | 2–3 days | Keyboard and pointer journeys reach the app, peer and observed totals. Check 640 × 480 through 1440 × 900, 200% text, long labels, light and dark themes, empty and partial states. |
| 4. Review hints | 1–2 days | Repeatable tests explain every hint and reject missing samples, continuous traffic and tiny uploads. A dismissed hint leaves counts unchanged. |
| 5. Integration and release decision | 2–3 days | Run a 30-minute soak with 100 simulated apps and 1,000 flows, compare idle cost and peak memory, and check saturated buffers. Verify no observer-originated network requests, disk history or canary leakage. Run scanner, CLI, editor and packaging regression suites. |

**Total estimate for a macOS preview: 8–13 engineering days**, subject to the capability test. Release only the features supported by the measured tier. The first implementation task is the isolated measurement trial. No traffic was collected to prepare this proposal.
