---
date: 2026-11-24
pr: 91
commit: 08f071aab8
---

# The report split into modules, proved equivalent

**Context:** `report-ui/src`, D01M87PSM9YQGGW3YQ5X4XCJP63

The 5,632-line `seikika-report.js` became 26 ES modules bundled by esbuild 0.28.2 into the same embedded file (0.1 s). Equivalence was checked, not assumed: a Playwright script rendered every route of the S4S report with the old and the new file spliced into `index.html` and compared the shadow DOM, and found them identical; a deliberate change to one view's output made it report a difference, so the check can fail. `npm run check` fails CI when the committed bundle differs from `src/`.
