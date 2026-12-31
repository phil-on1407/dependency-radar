# Desktop design specification

**Decision to optimize** — A developer can identify the remaining vulnerable parent, understand the evidence and verify the next scan without opening a terminal. Keep work visible while switching between tree, findings and comparison.

## Visual references

The reference boards are synthetic design targets for a 1440 × 900 app viewport. Use them to align hierarchy, spacing and interaction, with real model values and native rendering in the product.

- [Light · dependency explorer](01-explorer-light.png)
- [Dark · comparison with one path remaining](02-compare-dark.png)
- [Light · incomplete evidence](03-incomplete-light.png)

## Anatomy and behavior

- Use tokens.json as the initial source for semantic colors, spacing and typography. Respect text scaling. System appearance by default, with explicit light and dark settings. Use the platform UI font and monospace only for IDs, paths and versions.
- Use a native window frame. A narrow left rail contains the project selector and navigation. Keep Settings and About & Credits at its foot. The toolbar shows context, data mode and a single primary action. A status line shows source freshness and scan coverage. In a real empty project never show sample numbers.
- At 1200 px and above use a 212 px rail, flexible main area and 352 px inspector. Permit resizing and restore defaults. At 960–1199 px collapse the rail and keep room for evidence. Under 960 px move the inspector to a dismissible overlay. Below 720 px use one pane with back navigation. At 360 px in the editor use native TreeView and full-width detail, no desktop chrome.
- Main content uses simple rows, clear section titles and aligned columns. Use layout space to communicate grouping. Keep one primary action per view. Avoid decorative metrics, gradients, repeated card containers, duplicated headings, marketing copy and arbitrary status scores.
- Use a consistent open-source line-icon family. Icons supplement text. Keep native menus, dialogs and shortcuts familiar to each OS. Provide accessible names, visible focus and tooltips for collapsed controls. Use color and labels together. Support reduced motion and high contrast.
- Clamp panel widths and preserve every critical value at 200% zoom. Wrap long path segments or provide an accessible full-value detail and copy action. Avoid horizontal scrolling outside wide tables and large graphs. Preserve the selected context across resizing.
- Body 14/21, table 13/20, metadata 12/18, title 22/30. Use tabular digits for counts. Default rows 40 px, compact rows 34 px. Keep touch targets at least 44 px where touch is active. Use at least 4.5:1 text contrast and 3:1 for essential component boundaries and states. Verify rendered states, including selection and disabled text.

## Screens and next actions

| View | Main information | Next meaningful action |
|---|---|---|
| Welcome | Open a local project, try sample, local-first explanation | Open project |
| Project setup | Detected files, unsupported formats, privacy mode, optional installed checks | Scan locally |
| Overview | Items needing attention, stale coverage, last successful scan | Review findings |
| Dependencies | Tree, search, scope, path counts, affected versus unknown | Why installed? |
| Findings | Prioritized sortable rows with source evidence and conditions | Inspect the selected finding |
| Review fixes (from a finding) | Candidate fixes, blocking constraints, estimated changes and tests | Compare snapshots |
| Compare | Remaining, introduced, resolved and unverified rows, changed paths | Rescan or retry missing lookup |
| Portfolio | One row per project with last checked date and gaps | Open a project |
| Network | Opt-in macOS activity by process, time window, sent and received bytes and numeric peer | Inspect a process or stop and clear |
| Settings | Appearance, sources, retention, notifications, key management | Save reviewed changes |
| About & Credits | Version, code license, contributors, data references, author and Ko-fi | Open chosen external link |

### Details and language

Ordering for the inspector: title and version, technical status, parent path, evidence, impact conditions, actionable next step, original source. Keep AI assistance secondary and optional. Preserve the inspector when switching among relevant views. A single path may be fixed while another is open.

| Situation | English copy | Action |
|---|---|---|
| No advisory cache | Advisory data has not been checked. | Review lookup settings |
| Partial scan | 1 version could not be checked. The previous finding remains unverified. | Retry lookup |
| No matching results | No matches in the checked packages. | View coverage |
| Incomplete lock | The manifest gives a range. The installed version is unknown. | View source file |
| Mixed state | 1 of 2 paths still uses the affected version. | Show remaining path |
| Fixed in lock only | Resolved in this lockfile. Installed copies have not been checked. | Check installed copies |
| No supported patch | No verified fix is available from this source. | Open advisory |
| No AI | Add a provider to request an optional explanation. | Configure provider |

### Interaction checklist

Use the platform Find shortcut to focus search. Use arrows for tree navigation, Enter for the default item action, Escape to close detail and restore focus. Keep Tab order logical, support Space on buttons and expose changes via polite announcements. Provide alternatives for graph-only interactions. Never steal a shortcut from an editor with an existing binding. Put destructive settings behind an explicit scope preview. Opening an external source is a deliberate action. Avoid blocking paid prompts and unsolicited notifications.

## Owner-directed v2 visual update after step 56

Network is a device view and requires no open project. Its consent screen precedes collection. The active indicator and Stop and clear must remain reachable when switching tabs. Display unknown measurements as a dash, measured idle counters as zero, pauses as gaps and review hints as dismissible observations. Escape from process details restores list focus. Keep dependency graph search and process search independent.

Use the supplied security overview, dependency network and inspector reference boards in the local review directory. A common top bar carries the product, project, data mode, search and scan action. The Overview fills the workspace. Graph mode starts with a compact rail and a dotted canvas. Selecting a node opens evidence and all displayed routes to that package. Keep manual theme switching and keyboard tree navigation. Unknown scores, missing history and incomplete coverage must stay distinguishable from verified zero. The UI never synthesizes a branch name or a provider recommendation.
