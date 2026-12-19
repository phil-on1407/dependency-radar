---
name: radar-editor
description: "Implement the VS Code and Cursor extension, CLI bridge, diagnostics, tree view or platform-specific VSIX."
---

# Editor

Work from the project root. Follow AGENTS.md and the active numbered prompt.

1. Read docs/DELIVERY.md. Gate execution on trust, platform and an explicit root. Use a bundled executable selected by platform and architecture. Resolve absolute paths under the extension install directory.
2. Invoke without a shell. Validate message size, version, file URI ownership and scan ID. Handle multiple roots, partial stdout, cancellation and extension disposal.
3. Use native views for navigation and diagnostics. Webviews must have a restrictive CSP, minimal message types and no arbitrary HTML. Reuse shared contracts and keyboard labels.
4. Verify manual VSIX installation independently in both editors with desktop closed. Do not claim remote, web or untested editor support.

## Evidence to leave

Record editor and OS versions, install method, command smoke results, trust behavior and any tests still pending.
