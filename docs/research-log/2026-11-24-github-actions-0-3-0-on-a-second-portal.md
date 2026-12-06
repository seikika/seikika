---
date: 2026-11-24
pr: 91
commit: 08f071aab8
---

# github-actions 0.3.0 on a second portal

On the OpenFGA portal the package's scorecards were named `maintainer-ci-security` and so on, S4S's naming. 0.3.0 takes `prefix` (default empty) and `owner`; S4S passes `prefix: maintainer-`, so its scorecard names and ratchet baseline are unchanged (`seikika test portal` 132/132, the package's tests 11/11 under the new default names).
