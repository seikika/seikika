---
date: 2026-12-03
pr: 343
commit: cf48dd17c2
---

# Rubrics reviewed like rules

`meta-rubric` was the only standard for rubrics, and it saturated: 6 of the 8 rubrics in Seikika for
Seikika were gold on it, and none had been judged. meta-scoring 0.6.0 adds the `rubric-quality`
rubric (seven criteria, each with guidance and a passing and a failing example) and the advisory
`review-rubric` card, wired through a new `assessesRubric` relation; decision
[D01M8XH5HSWCWZE1TZ53R3AHZA9](../decisions/D01M8XH5HSWCWZE1TZ53R3AHZA9.md). Seikika for Seikika
tracks both cards at gold in the campaign `sharpen-rubrics`. No Rust changed: freshness reads the
assessment's existing `rubricCurrent`.

One agent (claude-code) assessed all nine rubrics, after `seikika assess brief rubric:seikika/<name>
--portal .seikika --skip runner,github-actions`. Six failed, two were unsure and `writing-quality`
passed; the findings are summarised in
[scorecards-for-scorecards.md §6.1](../design/scorecards-for-scorecards.md#61-assessments-and-rubrics-are-standards-too-d80).
Two checks against the data changed verdicts before they were written: `scorecard-quality`'s
`actionable` was first judged redundant with `meta-rule`, but 16 of its 62 uses fail for reasons no
rule checks; and `testing-contract-quality`'s three always-pass criteria were read against two of
their assessments, whose passes cite negative controls. `rubric-quality`'s own assessment was
written by its author and is unsure on `fails-when-it-should`; every assessment here still needs an
independent `assessment-quality` review.

Ran, with the binary built from the working tree:
- `seikika validate .seikika` and `seikika validate packages/meta-scoring/tests`: 0 errors.
- `seikika test .seikika`: 192 passed, including two new expectations that pin every
  `review-rubric` rule both ways on four fixture rubrics (none, bronze, silver, gold).
- `seikika test packages/meta-scoring/tests`: 6 passed, including a clean rubric review at gold and
  a rubric-quality edit making one stale.
- `seikika assess check .seikika`: rubric-quality 9 fresh, 0 stale, 0 missing.
- `seikika report .seikika --skip runner,github-actions -o json`: `meta-rubric` gold for 7 of 9
  rubrics (`storybook-review-quality` and `writing-quality` bronze on `guided`); `review-rubric`
  none for six, silver for `rubric-quality`, `testing-contract-quality` and `writing-quality`. The
  new card, its rules and the `Rubric` review fields are gold on `meta-scorecard`, `meta-rule` and
  `meta-field`.
- `seikika skills check .seikika/writing-skill.json site-page:npm/site/src/content/docs/packages/meta-scoring.md`:
  every automated rule passed; the guide sections remain for manual review. The page's example
  command is the brief above.
- `pnpm --silent verify:package meta-scoring`: manifest, validate, fixtures (6 expectations) and
  site build passed; the browser step could not start because Playwright's chromium headless shell
  1255 is not installed here (only 1243 is).
