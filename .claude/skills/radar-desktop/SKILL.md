---
name: radar-desktop
description: "Work on Tauri commands, native dialogs, SQLite persistence, event delivery or platform-specific integration."
---

# Desktop

Work from the project root. Follow AGENTS.md and the active numbered prompt.

1. Keep policy and computation in Rust. Define small typed commands. Use scoped handles, allowed destinations and capability checks in the backend. Keep arbitrary filesystem and shell access out of WebView commands.
2. Bound background jobs, send progress with stable IDs and honor cancellation. Reject stale events after a project switch. Serialize writes and wrap snapshot promotion in a transaction.
3. Use OS app data folders, test migration and rollback with disposable databases and exclude credential material. Check behavior on denied paths and unavailable secure storage.
4. Use native controls for file choice and external URLs. Test clean setup and restart with previous data, including Unicode and space-containing paths.

## Evidence to leave

Leave command contracts, capability changes, lifecycle tests and the actual host/runtime tested. Add native checks to the platform matrix.
