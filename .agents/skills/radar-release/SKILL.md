---
name: radar-release
description: "Prepare reproducible desktop installers, CLI archives, VSIX packages, open-source notices, CI or release readiness."
---

# Release

Work from the project root. Follow AGENTS.md and the active numbered prompt.

1. Use docs/DELIVERY.md. Inventory required binaries by OS and architecture. Pin tools and dependencies, minimize permissions, isolate signing from pull requests and exclude local state or secrets.
2. Build on supported hosts. Validate checksums against produced bytes. Verify signing and notarization separately. Exercise install, launch, scan, restart and uninstall with fresh profiles.
3. Review data-source terms, notices, README, support limitations, credits, channels and rollback steps. Capture tested versions and blockers in the release matrix.
4. Prepare artifacts locally or in private CI. Publishing, tagging, uploading reports and submitting to a marketplace are separate owner actions requiring explicit authorization.

## Evidence to leave

Leave a verification matrix with artifacts, checksums, signatures, tested hosts, known gaps and a clear release decision.
