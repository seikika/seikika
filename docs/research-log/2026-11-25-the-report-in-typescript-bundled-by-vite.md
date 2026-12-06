---
date: 2026-11-25
pr: 91
commit: 08f071aab8
---

# The report in TypeScript, bundled by Vite

**Context:** `report-ui`, D01M880QMWD7Z7FTGKJT99AHWBX

The 26 modules and the stories became TypeScript 7.0.2 under `strict`, with `ReportData` (`src/types.ts`) as the type of the JSON `seikika report` writes, and Vite 8.3.5 (the version `ui/` pins) replaced esbuild as the bundler, in library mode with IIFE output. The first `tsc` run reported about 250 errors with `noImplicitAny` off; besides missing types and nullable DOM lookups they included two calls through `oninput()` that only worked because the handler ignored its event, now `dispatchEvent(new Event("input"))`. With `noImplicitAny` on, 552 remain (389 unannotated parameters), so it stays off for now. Equivalence: the shadow DOM of all 53 stories was snapshotted under the esbuild bundle and the Vite bundle and was identical, except a "days left" count that crossed midnight between the runs; the probe passed 212 of 212; filters, folds and jump links were clicked in a page built with the old bundle and one with the new, with identical DOM afterwards. Vite rewrites string quoting, so one Rust test that matched `<slot name="header">` in the bundle now accepts either quoting. Measured: `tsc` 0.25 s, the bundle check 0.2 s, `npm run check` 0.5 s (0.15 s before), `build-storybook` 1.3 s. The bundle is 287 KB (esbuild's was 310 KB).
