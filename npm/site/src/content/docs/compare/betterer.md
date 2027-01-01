---
title: Seikika ratchets vs Betterer
description: When to use Seikika report ratchets or Betterer for preventing quality regressions.
sidebar:
  order: 6
relationship: replace
peer: Betterer
peer_url: https://github.com/phenomnomnominal/betterer
last_verified: 2026-11-26
claim_sources:
  - https://github.com/phenomnomnominal/betterer
  - https://github.com/seikika/seikika/blob/main/docs/design/ratchets.md
---

Betterer can already catch a regression against a saved result. If that covers your repository, keep it. Try Seikika when the decision depends on scores or evidence from several sources.

| Area | Betterer | Seikika |
|---|---|---|
| Checks | Tests in a JavaScript or TypeScript project | Scorecards over connector records and tool outputs |
| Baseline | `.betterer.results` | A JSON results file, such as `.seikika/results.json` |
| CI | Checks for regressions and changes to expected results | `report --baseline … --ci` checks for regressions and baseline staleness |

If your project already uses Betterer, keep its tests in CI. Seikika's Workspace connector can read `.betterer.results` for reporting. Follow the [ratchets guide](/operators/ratchets/) when you want one baseline for several tools or a standard shared across projects.

Seikika learned the committed-baseline workflow from Betterer. See [Running Betterer](https://phenomnomnominal.github.io/betterer/docs/running-betterer/) and [Seikika's ratchet design](https://github.com/seikika/seikika/blob/main/docs/design/ratchets.md).

## Try one regression

Choose an existing Betterer check with known debt. Keep its baseline and try a change that adds one finding in a disposable branch. Compare the evidence a reviewer gets from the existing job with the Seikika report. If the current job already identifies the change and nobody needs a cross-tool report, that job answers the question.
