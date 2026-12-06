---
date: 2026-11-20
commit: 03f3c51010
---

# Betterer and alternatives

**Context:** D67

Read from source: `phenomnomnominal/betterer` (HEAD 2025-08-09; npm: 5.4.0 on 2022-08-09, 6.0.0-alpha.1 on 2024-12-01; GitHub search: 639 stars, about 295 `.betterer.results` files in public code). Baselines in ESLint (bulk suppressions), PHPStan, basedpyright, golangci-lint (`new-from-*`) and OpenSSF Scorecard (19 default checks; 1.3M repos weekly) read from their repositories; detekt, RuboCop and SonarQube unverified (docs not reachable or not matched). `.betterer.results` parser in the workspace connector, tested on a file from Betterer's own test snapshots. Details: [design/ratchets.md](../design/ratchets.md)
