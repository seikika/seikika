---
date: 2026-11-28
pr: 196
commit: 10ae754b8e
---

# Good Standard, Bad Standard evidence calibration

Two independent Codex reviewers scored ten fictional evidence packets before seeing the answer key.
They agreed on all ten and corrected the draft judgment about an incomplete quickstart.
The [review record](https://github.com/seikika/seikika/blob/6432b64379cdade9061b2509f4038640b6abd973/sites/good-standard-bad-standard/public/compatibility/v1/review.json) preserves the original key and their reasons.

Native replays found the deliberately invalid context in actionlint 1.7.12 and undefined name in Ruff 0.14.0.
Lighthouse 13.6.0 returned mobile performance medians of 100 and 56 on the clean and delayed checkout fixtures
(three captures each, budget 90). The [replay guides](https://github.com/seikika/seikika/blob/6432b64379cdade9061b2509f4038640b6abd973/sites/good-standard-bad-standard/src/evidence)
identify each input, expected result and raw artifact. A fresh download from the Cloudflare preview reproduced
the calibration self-test and the archived catalog recount.
