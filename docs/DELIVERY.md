# Distribution plan

Build one project on supported native runners. Keep a common version and tested schema across CLI, desktop and extension. Start with GitHub Releases as the proposed download channel. Do not publish during development. Verify current installer and editor requirements before shipping.

- macOS Intel and Apple Silicon DMGs and matching CLI archives. Record compatible minimum OS, code signing, notarization and clean-profile launch.
- Windows x64 NSIS EXE, MSI and CLI. Check WebView2, install scope, paths, elevation requirements and signature status.
- Ubuntu x64 deb, AppImage and CLI. Record tested LTS versions, required WebKitGTK and system packages, desktop launch and unavailable keyring behavior.
- Platform-specific VSIX packages bundle the correct CLI. Use a stable extension identity, tested engine range and a version handshake. Use no shell, no untrusted PATH lookup, no automatic binary download. Respect workspace trust. Verify VS Code and Cursor independently with desktop absent. Remote SSH, WSL, containers and web are out of scope until tested.

Build unprivileged pull requests separately from signing jobs. Do not expose credentials to untrusted workflows. Keep unsigned local artifacts labeled. Produce checksums and dependency notices for each artifact. Check content, fresh install, upgrade with existing snapshots, sample scan, cancellation, offline mode, creator links, uninstall and rollback. Do not recommend disabling platform protections.

Document exact working self-build instructions, license, support matrix, source attribution, vulnerability reporting and privacy boundaries. Review separate data redistribution terms for each feed. Retain explicit blockers for owner-only signing, brand clearance and external submissions.
