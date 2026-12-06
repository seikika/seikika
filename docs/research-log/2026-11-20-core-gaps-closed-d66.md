---
date: 2026-11-20
commit: 03f3c51010
---

# Core gaps closed (D66)

Rule evidence, `scorecard_report`/`seikika scorecard`/`/v1/scorecards`, `scores` in query filters, `seikika report` (md/json/html) with a ratchet baseline, dropped-relation diagnostics, refresh change lists, `SEIKIKA_MCP_TRACE` + runner `tally`, `get` fields/outbound, structured `scorecard_status` filter, help on every CLI argument. MCP contract tests 7/7 (new: scorecard_report, query-by-scores, get fields/outbound, refresh changes); `seikika test portal` 22/22; reference outputs byte-identical; parity 25/25. `report --skip runner` 1.3 s; full report (tests, clippy, MCP trace) about 2 min, observing all 12 tools. Ratchet checked by mutating a fixture copy: 2 regressions and 1 improvement reported, exit 1. **The ratchet caught a real regression** in this change (runner `execute` complexity 16 > 15); fixed by splitting it, baseline untouched. HTML report 38 KB, no console errors, no horizontal scroll at 390 px (Playwright, light and dark)
