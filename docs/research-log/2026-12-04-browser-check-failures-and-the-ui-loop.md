---
date: 2026-12-04
pr: 359
commit: df1a494c4b
---

# Browser-check failures and the UI loop

- Traced three CI-only failures in one report UI pull request. The service catalog test's
  `Search` searchbox name also matched a new searchbox. The package guide check read parameter rows
  before the reference page loaded. A probe read a link while the home it replaces was on screen.
  None reproduced locally, including with Chromium's CPU throttled four times.
- A deliberately broken probe contract now reports the line that threw, Playwright's waiting step
  and a screenshot per failing view. `scripts/check-browser-waits.mjs` found twelve more non-waiting
  reads after an action across five browser scripts. One was a `count() === 0` that passed against
  the previous page. After the fixes, the story probe (688 views), `smoke.mjs` and
  `federation.mjs` pass. The organization block of `smoke.mjs` needs the public organization
  snapshot, which this container could not build (HTTP 403 from the GitHub organization), so only
  CI's pages workflow exercises its fixes.
- Timed the UI loop on a 4 vCPU container with warm caches. The full story probe takes 290 s
  against 33 s for 53 stories; the per-view time grew 2.7 times. [Measured loop](../design/maintainer-sdlc.md#3-measured-loop-4-vcpu-container-warm-caches)
