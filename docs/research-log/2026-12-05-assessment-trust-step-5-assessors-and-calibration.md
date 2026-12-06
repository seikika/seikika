---
date: 2026-12-05
pr: 377
commit: 640b21be9a
---

# Assessment trust, step 5: assessors and calibration

Calibration (D01M92BWVM0DGQ2WAM3F7CZGK53, [assessment-trust.md](../design/assessment-trust.md) §6)
was run on a disposable portal and on this repository's fixtures.

| Check | Result |
|---|---|
| `seikika assess calibrate PORTAL --rubric thing-review --brief` on a copy of the CLI test's portal, with two cases (one expecting `fail`) | The brief lists both cases, the criterion, the rubric hash and a run template, and never the word `expected` |
| `seikika assess calibrate PORTAL` after two runs by `careful` (both right) and one by `generous` (passes everything) | `careful`: agreement 1.0, fail recall 1.0, stability 1.0, qualified. `generous`: agreement 0.385, fail recall 0.0, stability shown as "one run", not qualified. A run on an old rubric hash is listed as set aside, after the table |
| `crates/seikika-cli/tests/assess.rs` `an_assessor_qualifies_on_the_calibration_cases` | The same, then `assess check -o json` reports the assessment by `generous` with `assessorId` `generous` and `qualified: false` |
| `calibration.rs` unit tests (4) | Assessor ids; AC1 is 1.0 for perfect agreement and below 0.6 for an always-pass assessor; an assessor that repeats itself and finds the fails qualifies, a flaky one (fail recall 0.5) does not, and runs on another hash are set aside; a set with no expected fail or an unknown criterion reports both problems, a second case under a taken name is refused rather than merged, and a set with no cases says so. The OCR review of this step found the last two gaps |
| `seikika test .seikika` | 219 passed. The first run of the new test failed: `qualified-assessor` read `unknown`, not `pass`, under a rubric without calibration, because `assessorQualified` is null there. The check now treats a missing value as a pass |
| `seikika skills check '.seikika/writing-skill.json' 'site-page:npm/site/src/content/docs/operators/assessments.md'` | All six structural rules pass after the "Check whether an assessor can be trusted" section, whose sample output is the run above |

Not verified: whether real agents qualify on a real rubric. Step 6 adds the first calibrated rubric
in this repository.
