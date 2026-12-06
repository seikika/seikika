---
date: 2026-11-24
pr: 91
commit: 08f071aab8
---

# Second design loop on the hosted report

**Context:** D01M868BY0KJNEYE9WBFZYEYFYH

`design-audit/scripts/capture.cjs` (Playwright 1.49.1, axe-core 4.10.2) over 14 routes × 1280×800 and 390×844 × light and dark, plus a full-page shot cut into 800 px tiles, against `seikika report portal --skip runner,github-actions -o web` with zizmor 1.32.0, actionlint 1.7.12 and ruff 0.14.0 on `PATH`. Six reader tasks were fixed before the first capture. Each round was scored by a fresh local agent that saw only its capture, `metrics.json`, the live page and the rubric. Baseline: 1 of 6 tasks, usability 23, joy 10. Round 1: 6 of 6, 31 and 11. Rounds 2, 4, 5 and 6 each kept the loop going (U8, U1, U10 fell; U10 did not recover); rounds 7 to 36 met the bar with no fall only in rounds 18 and 28, and the usability total sat at 34.2 (standard deviation 1.6) over rounds 15 to 36, with falls and rises equally likely (14% of comparisons each); the loop ended on that plateau at round 36 with 6 of 6 tasks, usability 34 and joy 13, and its process was audited in [design-loop-efficiency-2026-11-24.md](../audits/design-loop-efficiency-2026-11-24.md). Serious axe nodes were 0 on every route in every round once the capture settled entry fades inside shadow roots (round 3). From round 6 the capture records `mobileOverflow` (scrollWidth − clientWidth at 390 px) per route; the entity page was 150 px over before its fix and every route is 0 after. Record: [seikika-report-2026-11-24-2.md](../audits/seikika-report-2026-11-24-2.md).
