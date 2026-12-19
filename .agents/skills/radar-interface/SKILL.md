---
name: radar-interface
description: "Design or review a Dependency Radar desktop screen, filter, table, graph, inspector, dialog or compact editor panel."
---

# Interface

Work from the project root. Follow AGENTS.md and the active numbered prompt.

1. Read docs/design/UI.md and reference images. Identify the developer decision, the one primary action and the data that supports it. Draw the narrow layout first.
2. Use docs/design/tokens.json and shared components. Prefer a compact list, honest counts and a linked inspector. Use consistent column alignment and preserve search, scroll, filters and focus across navigation.
3. Implement keyboard and pointer paths. Model initial, loading, empty, error, partial, stale, canceled and success states as appropriate. Pair every status color with text. Use plain English.
4. Render small and large widths, both themes and enlarged text with long names. Inspect actual screenshots. Fix clipping, ambiguous states, low contrast, unreachable controls and focus loss.

## Evidence to leave

Record view, dimensions, theme, keyboard route and screenshot paths or explicit unverified items. Run docs/design/REVIEW.md for changes that affect layout.
