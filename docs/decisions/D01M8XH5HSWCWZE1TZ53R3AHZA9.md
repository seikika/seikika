---
id: D01M8XH5HSWCWZE1TZ53R3AHZA9
decided: 2026-12-03
---

# Rubrics are reviewed like rules

## Decision Outcome

**A rubric gets an agent-judged review card, `review-rubric`, and a rubric to judge it with, `rubric-quality`, both in the meta-scoring package.** D80 ([D01M7WJVW700000000000000000](./D01M7WJVW700000000000000000.md)) scored rubrics only deterministically: `meta-rubric` checks that a rubric is described, used, guided and illustrated ([D01M8T3DM5SCP2P655X354E65MY](./D01M8T3DM5SCP2P655X354E65MY.md)). Those are properties of form. When this was decided, 6 of the 8 rubrics in Seikika for Seikika were gold on `meta-rubric` and none had been judged, yet a rubric decides every verdict made with it.

## Confirmation

`rubric-quality` asks seven questions a check can't answer: can an assessor answer each criterion from the sources the rubric names; does each criterion ask one question; does its guidance say what counts as fail; do its examples calibrate; do the criteria cover the subject's known risks; is a criterion that always passes earned; and does any criterion repeat another or a deterministic rule. `review-rubric` follows `review-rule` and `review-scorecard` (D79, [D01M7WHQA9G0000000000000000](./D01M7WHQA9G0000000000000000.md); [D01M831P5QWJQ4A2FT85N5MXJQF](./D01M831P5QWJQ4A2FT85N5MXJQF.md)): bronze, no open finding; silver, a current review; gold, a clean, cited review with no doubts and a passing independent review. It is advisory, because a review goes stale when the rubric changes. Freshness uses the assessment's `rubricCurrent`, as `Assessment` reviews do, so no new connector fact is needed.

`rubric-quality` judges itself: the recursion stops there, as it does for `assessment-quality` (D80). Its own assessment can reach silver, but gold needs another assessor's review of it, as every rubric's does. Seikika for Seikika tracks both cards at gold in the campaign `sharpen-rubrics`.

## More Information

**Status:** ✅

**Where:** [design/scorecards-for-scorecards.md](../design/scorecards-for-scorecards.md) §6.1 · [packages/meta-scoring](../../packages/meta-scoring/README.md)
