---
name: radar-scanner
description: "Implement read-only project discovery, filesystem boundaries, cancellation, local package checks and Tauri scanner access."
---

# Scanner

Work from the project root. Follow AGENTS.md and the active numbered prompt.

1. Read docs/PRIVACY.md. Accept an explicitly selected root handle. Restrict relative paths and revalidate on read. Account for symlinks, junctions, UNC paths, case differences, path replacement and permission errors.
2. Use bounded readers for approved data files. Omit VCS folders, secret files, build output and vendor trees. Keep the optional installed-version reader separate.
3. Treat discovery errors as structured coverage gaps. Propagate cancellation across worker boundaries and discard stale results by scan ID.
4. Prove the scanner cannot modify the fixture tree, invoke interpreters or invoke hooks. Use generated temporary test trees and fake network clients.

## Evidence to leave

Leave a containment test, resource-limit test, cancellation test and a before/after file inventory. Record platform cases deferred to CI.
