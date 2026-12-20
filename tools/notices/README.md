# Supplemental notices

The offline generator matches the exact resolved package and version. Source links identify the Git revisions recorded in each Cargo package. The objc2 repositories use the same upstream LICENSE.md. The generator includes that notice with the MIT permission terms from [SPDX](https://github.com/spdx/license-list-data/blob/main/text/MIT.txt) and the package authors recorded in Cargo. The selectors notice includes the upstream file header and [Mozilla Public License 2.0](https://www.mozilla.org/media/MPL/2.0/index.txt). The tree-sitter Unicode notice and both yaml-rust2 license texts come from their installed packages.

The two macOS notification crates use the MIT notices from the exact repository revisions recorded by Cargo. The source archive includes the Apache-2.0 text and a separate copyright NOTICE.

The Windows WebView2 and Linux dlopen2 notices come from their pinned Git revisions. libappindicator-sys shares the MIT notice with its parent only when both registry packages identify the same revision. A missing license text stops packaging.

Run `node tools/notices.mjs` after updating Cargo.lock. Review new versions and licensing terms independently before redistribution, including SDK-derived bindings. This collection verifies text availability only.
