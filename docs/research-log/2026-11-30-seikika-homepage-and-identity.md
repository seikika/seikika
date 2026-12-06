---
date: 2026-11-30
pr: 277
commit: b620a326c0
---

# Seikika homepage and identity

Compared open-source and commercial developer-tool homepages, drafted three marks and palettes, and reviewed two concept revisions with an independent agent. The [brand and research brief](../design/homepage-brand.md) records the selected direction, illustration tradeoffs and browser findings. The [homepage publishing standard](../design/homepage-publishing.md) extends the docs criteria to first-visit comprehension and product evidence.

With the source-built CLI and Workspace connector, replayed the homepage’s quickstart output in a disposable Git checkout. Moving `portal.md` produced exit 1 and the displayed link finding. Restoring it produced exit 0. Both Starlight entries passed all six structural rules. The docs build and published UI smoke test passed, including 65 general pages at 320 CSS pixels. Independent Chromium review confirmed the revised page at 1440, 390 and 320 pixels with zero axe findings in the selected rules. The production build used local report fixtures.
