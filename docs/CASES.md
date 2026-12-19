# Four deterministic acceptance cases

The test inputs under examples/scan-cases contain data only. Do not install them. The two parent packages are invented. Each parent has one nested physical lodash copy. The fixture intentionally covers only the npm lodash advisory GHSA-35jh-r3h4-6jhm / CVE-2021-23337. Its scope and timestamps are synthetic. Never display the sample as current intelligence or interpret the single patch as proof that all vulnerabilities are fixed.

| Case | Runtime order-api | Dev report-builder | Fixture lookup | Expected |
|---|---|---|---|---|
| A | 4.17.20 | 4.17.20 | Complete | One advisory group, one affected version, two copies, two affected paths |
| B | 4.17.21 | 4.17.20 | Complete | Same advisory still open through report-builder only |
| C | 4.17.21 | 4.17.21 | Complete | No remaining affected path for this advisory in this lockfile |
| D | 4.17.21 | 4.17.21 | Shared lookup timeout | Two unknown paths, one unresolved version, previous result unverified |

Read package-lock.json and the case-specific source.json independently. The fake transport must return only responses corresponding to queried keys. C and D have the same lockfile. Use a fresh isolated cache or force a refresh and mark the retained result stale. A timeout on their shared key affects both routes. The expected.json file is an assertion oracle, never input to the scanner. The OSV-like record is abbreviated for deterministic tests.

Add these additional regressions during development: a physical node shared by two parents, a dependency cycle, a mixed-scope version, a withdrawn advisory with a live alias, no-CVE records, a suspended API, incomplete pagination, a newly disclosed issue without file changes, a still-installed old copy after C, and a missing workspace. Include a long, unfamiliar package name to rule out hard-coded logic.
