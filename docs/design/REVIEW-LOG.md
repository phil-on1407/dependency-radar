# Visual & Usability Review Log (Step 28)

This log records observed verification results against [UI.md](UI.md) and [REVIEW.md](REVIEW.md) on the local macOS Apple Silicon host (`macOS 15.7.7 arm64`, Node `v22.24.0`, Vite web bundle rendered via headless Google Chrome). Native Tauri webview, Windows WebView2, Linux WebKitGTK, and external assistive technologies (VoiceOver/NVDA/Orca) were **not** manually audited on this runner and are explicitly marked **Pending**.

No pilot users participated in this pass. No user-test metrics are invented.

## Required Journeys (Automated + Rendered UI)

| Journey | Method | Observed Result | Notes |
| --- | --- | --- | --- |
| 1. Sample B → remaining affected parent (`report-builder`) → CI relevance | `DemoWorkflow.test.tsx`, `AccessibilityJourneys.test.tsx`, rendered DOM | **Pass** (automated + visual) | 2 deliberate clicks/keys from Overview; keyboard focus stays inside the main flow; remaining affected path badge preserves exact wording (`1 of 2 paths still uses an affected version`). |
| 2. B → C → D (`Unverified` on timeout, scope, cause, retry action) | `DemoWorkflow.test.tsx`, `.local-review/step-28/case-d-1440x900-dark.png` | **Pass** | Timeout replaces resolved claims with `Unverified`, displays `One version could not be checked`, `Installed drift checks` panel, and `Retry lookup`. |
| 3. Cold offline start → inspect Settings consent → About & Credits | `AccessibilityJourneys.test.tsx`, `welcome-1440x900-light.png`, `settings-800x600-light.png`, `credits-1280x800-light.png` | **Pass** | Zero outbound calls and zero demo calls on cold launch; duplicate toolbar `"Open sample"` button removed so Welcome shows `"Open project"` (primary) and `"Try sample"` (secondary); Settings & Privacy and About & Credits open cleanly with zero open projects and zero AI config. |

## Viewport & Theme Matrix

Screenshots are stored locally in gitignored `.local-review/step-28/` (excluded from repository commits and distribution bundles).

| Capture | Viewport | Theme | Outcome |
| --- | --- | --- | --- |
| `welcome-1440x900-light.png` | 1440×900 | Light | **Pass** — Quiet Welcome, no duplicate toolbar button, clean spacing and local-only badge. |
| `case-d-1440x900-dark.png` | 1440×900 | Dark | **Pass** — Compare B→D shows `Unverified`, drift notes, retry button, readable contrast. |
| `credits-1280x800-light.png` | 1280×800 | Light | **Pass** — Exact attribution `Phil On` (`https://philon.net`) and `Support on Ko-fi` (`https://ko-fi.com/philon1988`), advisory sources, licenses, trademark clearance note. |
| `settings-800x600-light.png` (before fix) | 800×600 | Light | **Defect found** — Default-open `inspectorOpen` overlay drawer obscured the right half of `Settings & Privacy`. |
| `settings-800x600-light.png` (after fix) | 800×600 | Light | **Pass** — Fixed in `apps/desktop/src/App.tsx`: `inspectorOpen` initializes to `window.innerWidth >= 960` and inspector stays hidden on `settings` and `credits` views. |
| `case-b-1024x768-light.png` | 1024×768 | Light | **Observation** — Layout fits cleanly without horizontal overflow; captured mid-load (`Loading sample snapshot...`), revealing a minor polish gap where the empty-state copy renders briefly before the async sample snapshot arrives in standalone Vite mode. |

## Defects Fixed in Step 28

1. **Duplicate cold-start CTA** (`apps/desktop/src/App.tsx`, `apps/desktop/src/DemoWorkflow.test.tsx`): Removed the duplicate `"Open sample"` button from the top toolbar when no project is open so the Welcome card owns the clear primary/secondary action pair (`"Open project"` / `"Try sample"`).
2. **Narrow-viewport Settings overlay** (`apps/desktop/src/App.tsx`): Initialized `inspectorOpen` using `window.innerWidth >= 960` and suppressed the inspector overlay on `settings` and `credits` views so narrow 800×600 windows never cover privacy or attribution controls.
3. **Tree container viewport scaling** (`packages/ui/src/tree/DependencyTree.tsx`): Updated scroll container height to `maxHeight: "min(440px, 52vh)"` so long trees remain usable at 600–768px viewport heights.
4. **Stale placeholder copy** (`apps/desktop/src/App.tsx`): Replaced outdated "scheduled for step 22/25" empty-state copy in Upgrade Plan and Reports views with current instructions.

## Remaining Limitations & Pending Checks

- **Minor transient loading state**: When `scanEnvelope` is still loading on `dependencies` with `mode=tree`, the fallback empty-state card can flash before data resolves. Tracked as a follow-up UI polish item.
- **High-DPI & scaling**: 125% / 150% / 200% OS display scaling was not visually audited on Windows or Linux.
- **Screen readers**: `[aria-live="polite"]` status region, `aria-pressed` segmented toggles, and semantic link/button labels are verified in DOM tests (`AccessibilityJourneys.test.tsx`); manual VoiceOver, NVDA, and Orca walkthroughs are **Pending**.
- **Native desktop shell & cross-OS renders**: Windows WebView2 and Linux WebKitGTK renders are **Pending** until CI or native hosts are available.
- **Pilot usability timing**: Target of at most three deliberate actions from Overview to the remaining affected parent is verified structurally (`2` actions in `DemoWorkflow.test.tsx`); real human pilot timing is **Pending** until private beta testers are recruited.

## Owner UI v2 follow-up · macOS arm64

Used the supplied overview, network and inspector boards as visual references. Added a persistent dark default, light and system controls, a full-width search bar, compact graph navigation and a three-ring application mark. The dedicated Upgrade plan menu was removed. Review fix remains available for affected versions.

- Production web build in isolated Chrome with Rust CLI A–D results through a local test bridge. The welcome, overview, network and inspector captures are under `.local-review/ui-v2` with width and theme suffixes for 800×600 dark, 1024×768 dark, 1280×800 dark and 1440×900 light. Verified Enter navigation, sample selection, affected filtering and detail dismissal. Fixed rail overlap and minimap crowding at compact widths.
- Native Tauri sample B showed the checked runtime path and affected dev path, source line, direct parent and fix version. The sample has no recorded upstream score so the UI shows Unknown. In real projects, the 30-day history uses the latest saved result per day. Incomplete and inventory-only results leave gaps.
- Manual screen reader, non-macOS and full OS zoom testing remain open. The network is a bounded path projection. Use Tree and the focused Why installed view for deeper exploration.

## Build 9 monitoring · 2026-12-20

The production web bundle ran in Chrome on macOS with an isolated synthetic bridge, no outbound requests and no real credential access. Keyboard Enter opened the saved test project and Settings. Space enabled file watching and requested notification authorization. Simulated denial kept file monitoring enabled, the system box unchecked and the fallback visible. No horizontal overflow occurred in the monitoring section or document. The scale tests used reduced CSS viewports and matching device scale factors. OS scaling, native banners and screen-reader narration remain unverified.

Local review captures under `.local-review/build9/` are excluded from distribution. The tested sizes were 1440 × 900 dark at 100%, 1280 × 800 light at 125%, 1024 × 768 dark at 150%, 800 × 600 light at 100% and 1280 × 960 dark at 200%.

## Step 57 · Offline coverage · 2026-12-31

Tested the production web build in isolated Chrome on macOS arm64 with a synthetic project bridge and local CLI index status. Current npm, stale RubyGems and missing PyPI showed two of four public versions covered. Enter opened Manage feeds, Index history and the active npm details. Returning to Overview preserved offline mode. No external page requests or horizontal overflow were observed. Reducing vertical gaps kept Scan visible at 800 × 600. At 640 × 480, focusing Scan scrolled it into view.

Local captures in `.local-review/step-57/` include setup and settings at 1280 × 800 light, 800 × 600 dark, 1440 × 900 dark and 640 × 480 light. Native WebViews, OS scaling and screen readers remain unverified for this change.

## Step 58 · Feed removal and coverage recovery · 2026-12-31

An isolated Chrome session on macOS arm64 used the production web build and a synthetic bridge with a Rust CLI scan. Keyboard navigation opened the stale RubyGems entry, reached Settings, canceled removal and then confirmed both RubyGems generations. The npm entry remained. No external page requests or horizontal overflow were observed. Captures in `.local-review/step-58/` cover 1280 × 800 and 640 × 480 light, 800 × 600 and 1440 × 900 dark. The Rust restart test used a disposable database.

## Step 61 · Network preview · 2026-12-31

On macOS 15.7.7 the packaged 1.2.0 WebView opened Network without a repository. It showed Off, Start monitoring and the data scope. Start monitoring focused Cancel. Cancel returned focus to Start monitoring and left the session off. The test did not approve device-wide observation.

Production web assets with a synthetic bridge passed keyboard entry, cancel, simulated consent, list, detail, Escape focus restoration, long process names, sorting, keyboard search, window selection, pause, resume, switching tabs, stop and stale message rejection. The first build retained the scroll position after confirmation on small screens. The corrected list starts at the top. No horizontal page overflow, external requests or browser errors appeared in the checks.

Local captures in `.local-review/step-61/` include 1280 × 800 light, 800 × 600 dark, 1440 × 900 dark, 640 × 480 light, 640 × 480 dark at double pixel density with enlarged text and 1024 × 768 light at 1.25× density. These browser tests do not establish native display scaling or screen-reader behavior.
