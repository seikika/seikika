---
name: assess-calibrate
description: >-
  Answers a rubric's calibration cases and scores each assessor (agreement, fail recall, stability) to show whether its verdicts on that rubric can be trusted. Use when an assessment is flagged as by an unqualified assessor, when a new model, harness version or skill version starts assessing, to requalify assessors on a calibrated rubric's new hash, and when adding cases or bars to a rubric's calibration. For which assessments a rubric edit makes due, use assess-impact; for whether one assessment is current, assess-check.
---

# seikika assess calibrate

1. Print the calibration brief for the rubric. It shows each case's description and facts, the
   criteria, the rubric hash and a run template, but never the expected verdicts. Do not open the
   case files before answering: the score only means something if you answer blind.
2. Answer every case and criterion as you would a real subject (`pass`, `fail` or `unsure`, with a
   reason when it helps), and write the run to the `runs/` directory the brief names. Fill in
   `assessor` exactly as your assessments do: `name`, `model`, `version` and `config`. A different
   value is a different assessor.
3. Score the runs. Repeat step 2 at least once more, in a fresh context, so stability is measured.
4. If you don't qualify, don't edit the run or the cases to pass. Report the measures; read the
   cases you missed only after scoring, and raise a disagreement with a case as a change to it,
   reviewed like any rubric change.

```
seikika assess calibrate .seikika --rubric skill-quality --brief
seikika assess calibrate .seikika --rubric skill-quality
seikika assess calibrate .seikika -o json
```

**Adding calibration to a rubric.** Give the rubric a `calibration` entry naming a portal
directory of cases, and optionally its bars:

```yaml
calibration: {cases: calibration/crate-design, minAgreement: 0.6, minFailRecall: 0.7, minStability: 0.85}
```

Each case file in that directory has a `description` and optional `facts`, which the brief shows,
and `expected`, a verdict per criterion, which it never shows. At least one case must expect
`fail`. Fix every expected verdict before any assessor answers, then run `seikika validate` and
`seikika assess calibrate` (without `--brief`) to check that the set has no problems. The
[assessments guide](https://seikika.com/operators/assessments/) has a worked example.

```yaml
description: A crate whose public API is one function taking eleven arguments.
facts: {publicItems: 1, longestSignature: 11}
expected: {small-contract: fail}
```

An assessor's id is `name/model@version#config`. It qualifies on a rubric when its runs on the
current rubric hash meet every bar: agreement (Gwet's AC1 with the expected verdicts, default 0.6),
fail recall (default 0.7) and, with two or more runs, stability (default 0.85). Runs on an older hash
or with a case unanswered are set aside. The command exits 1 when the case set is broken (no
cases, two cases with one name, an unknown criterion or verdict, a case expecting nothing, no case expecting a fail, a run without
`assessor.name`). Qualification is advisory: `seikika assess check` names an unqualified assessor
and `meta-assessment` stops its assessments at bronze, but its verdicts still count.

**Check answerers (L1).** A criterion may carry `checks`, yes/no questions a cheaper assessor
answers instead of the verdict. `--brief --checks` prints them with a template keyed by
`checksHash`. Answer each check `normal`, `abnormal` or `cant-tell`, never the criterion. Any
answer but `normal` escalates the criterion to a verdict assessor. A check answerer qualifies on
escalation recall (expected fails escalated, default ≥ 0.95), pass escalation (expected passes
escalated, default ≤ 0.4), abstention (`cant-tell` share, default ≤ 0.3) and stability. Its runs
never count as verdicts, and editing checks doesn't change the rubric hash. Record `assessor.effort`
and `assessor.usage` on every run so levels can be compared on cost.

From the Seikika checkout, try the experimental fixture. It defines checks for
`skill-quality`. For your own portal, substitute its path and a rubric that has both
calibration cases and criterion checks.

```sh
seikika assess calibrate experiments/checklist-triage/portal --rubric skill-quality --brief --checks
```
