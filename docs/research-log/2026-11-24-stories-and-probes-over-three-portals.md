---
date: 2026-11-24
pr: 91
commit: 08f071aab8
---

# Stories and probes over three portals

**Context:** `report-ui`

Storybook 10.6.8 builds 53 stories over five fixtures (Seikika for Seikika, OpenFGA, OpenFGA without comparison records, the repo starter, the starter with no data) in 1.5 s. `npm run probe` renders each at 1280×800 and 390×844 in light and dark (212 checks, 33 s on 4 workers) with axe-core 4.14.1. Its first run failed 46 of 212: `label-content-name-mismatch` (WCAG 2.5.3, 36 checks on all three portals, which loop 2's 36 blind audits and axe 4.10 had not flagged), `role-img-alt` on an empty bar (8, only in the no-data state) and sideways scroll on the OpenFGA campaign page (85 px) and the starter's scorecard page (29 px), seen on neither in S4S. After the fixes: 212 of 212 pass. A later run under heavy load timed out rendering one story in three views although it renders in under 250 ms alone, so the probe now retries a render timeout once and reports it.
