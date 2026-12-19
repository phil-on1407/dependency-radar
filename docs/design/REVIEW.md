# Visual acceptance checklist

Use actual builds for sign-off. Reference images are illustrations. Store sanitized captures outside distribution bundles. Add receipt entries with screenshot path, build, host, size, theme, steps and outcome. When a host cannot render, mark its verification pending.

## Three required journeys

1. Open the sample. From B find the remaining parent and inspect why it is relevant to CI. Target at most three deliberate actions from Overview. Verify the same result without a mouse.
2. Save B, compare C, then select D. A missing lookup must replace any resolved claim with Unverified. Confirm the remaining scope, cause and retry action stay visible.
3. Start cold and offline with no credentials. Inspect a real fixture project, switch to an approved online preview, cancel before sending, then confirm zero requests. Discover Credits without interrupting the task.

## Review matrix

| Surface | Test sizes | States or conditions |
|---|---|---|
| Native desktop | 1440×900, 1280×800, 1024×768, 800×600 | Light, dark, high scaling, narrow inspector, long names |
| Editor | 360 and 480 px sidebar | Dark and light, unknown severity, hidden and restored view |
| Table and tree | Small and large viewport | 0, 1 and 5,000 nodes, duplicates, cycles, mixed scope, no results |
| Errors | Each data view | Cold cache, stale data, timeout, permission denied, canceled, read-only path |
| Settings and AI | All supported input methods | No key, locked vault, invalid model, endpoint change, masked input, cancellation |
| Reports and Credits | Desktop and editor | Redacted preview, disabled external navigation, exact links and accessible names |

## Sign-off

- [ ] Inspect the full rendered window, including long strings and the last scrollable row. No clipping, unintended overlap, lost selection or inaccessible text.
- [ ] Check 100%, 125%, 150% and 200% scaling, focus placement, keyboard-only completion, accessible labels, status announcements, reduced motion and contrast.
- [ ] Verify logical reading order with an available screen reader. Report other platforms separately.
- [ ] Click every visible action. Remove placeholders and dead buttons. Confirm errors retain useful state and offer recovery.
- [ ] Inspect empty, loading, populated, partial, stale, canceled, offline and error states. Separate real results from samples. Spell-check all English strings.
- [ ] Fix defects and recapture changed views. Name files by step, view, state, theme, dimensions and platform. Keep raw customer material out of captures.
