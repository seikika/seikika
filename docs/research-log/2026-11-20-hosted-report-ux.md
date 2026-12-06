---
date: 2026-11-20
pr: 9
commit: 526b628338
---

# Hosted report UX

**Context:** D01M7XY1QYKW2D0HMSG50R0XTQH

Reviewed OpsLevel Maturity Report, Cortex Bird's eye / All Scorecards, Port scorecards, OpenSSF Scorecard viewer, and dashboard design patterns. No existing UX skill covered this; added `report-ux`. Report JSON gains `catalog` (kind → ids). Element opens on Overview (fleet stats, kind grid, scorecards ordered by none/bronze), Catalog browse, and Scorecards with level/outcome filters and every rule outcome. Regenerated `site/public/report/` (js ~29 KB, json ~385 KB). Ratchet `--update` then `--ci` matches with zizmor 1.32.0 and actionlint 1.7.12. Unit tests 7/7. Headless Chrome screenshots of `#overview`, `#catalog/Crate`, `#scorecard/maintainer-crate`. Not run: live Pages URL
