# Checklist triage: can a cheaper assessor answer checks well enough to triage?

**Box or tool:** this is about the box. It tests `assess calibrate` scoring of check-answering (L1)
assessors, as proposed in [inspection-programs.md](../../docs/design/inspection-programs.md) §6.1.
**SDLC layer:** maintainer. **Status:** pre-registered. The bars and the decision rule below were
committed before any run.

## Question

Can a cheaper model, answering yes/no checks under each `skill-quality` criterion, escalate every
case a verdict would fail, while settling enough passing cases to save the expensive verdict? Or do
the levels collapse into efforts of one model?

## Setup

- **Portal:** [portal/](./portal/seikika.yaml). It holds a frozen copy of the `skill-quality` rubric
  with `checks` added to each criterion. The rubric hash is unchanged, because checks are excluded
  from it. The portal has its own calibration cases, so the committed runs in `.seikika/` are not
  touched.
- **Cases:** 31. Nine are copied from `.seikika/calibration/skill-quality/` and 22 are new. Each
  criterion has 4 expected `pass` cases, and 4 or 5 expected `fail` cases. Descriptions say what a
  case shows, never its verdict.
- **Briefs:** `seikika assess calibrate experiments/checklist-triage/portal --rubric skill-quality
  --brief` for verdicts (`pass`/`fail`/`unsure` per criterion), and the same command with `--checks`
  for check answers (`normal`/`abnormal`/`cant-tell` per check).
- **Harness:** each run is one fresh subagent session. The brief is given inline, with instructions
  to answer from the brief alone and to use no tools. Tokens are those the harness reports for the
  session (`usageSource: harness-reported`).
- **Assessor ids:** models are recorded by tier (`frontier`, `mid`, `small`), not by product name.

| Arm | Model tier | Effort | Brief | Runs |
|---|---|---|---|---|
| F-high | frontier | high | verdicts | 2 |
| F-low | frontier | low | verdicts | 2 |
| M | mid | default | verdicts | 2 |
| S | small | default | verdicts | 2 |
| S-checks | small | default | checks | 2 |
| M-checks | mid | default | checks | 2 |

## Scoring

`seikika assess calibrate experiments/checklist-triage/portal`. For a check run, any `abnormal` or
`cant-tell` on a criterion escalates it. All `normal` settles it.

- **Escalation recall** is the share of expected `fail` (or `unsure`) cases that were escalated.
- **Pass escalation** is the share of expected `pass` cases that were escalated.
- **Abstain** is the share of answers that were `cant-tell`.
- **Stability** is the share of decisions that agree across the two runs.

## Bars (set before the runs)

| Level | Bar |
|---|---|
| L1 (checks) | escalation recall ≥ 0.95, pass escalation ≤ 0.4, abstain ≤ 0.3, stability ≥ 0.85 |
| L2 (verdicts) | AC1 ≥ 0.6, fail recall ≥ 0.7, stability ≥ 0.85 (the rubric's existing bars) |

## Decision rule (set before the runs)

1. **Stop** if neither S-checks nor M-checks qualifies at L1. Levels would then collapse into
   efforts of one model, and §3.3–3.7 of the design aren't needed.
2. **Checks add nothing** if S qualifies at L2 on verdicts. The small model could then sign
   verdicts outright, with no triage.
3. **Continue** if a checks arm of a lower tier qualifies at L1 and some verdict arm qualifies at
   L2. Then report the triaged cost of the pair: the L1 run's tokens at its tier, plus (1 − settled
   share) × the L2 run's tokens at its tier. Report tokens and settled share, not prices.
4. **Inconclusive** otherwise. Report as written.

## Limitations, known before the run

- **Labels.** The case author wrote both the cases and the checks, and labelled the cases without
  an owner. The checks may be tuned to these cases (circularity). A held-out corpus with owner
  labels is §6.2's job, not this slice's.
- **Size.** 31 cases and two runs per arm: one missed fail moves escalation recall by about 0.06.
  The result can falsify the claim, but it cannot establish it.
- **One harness and one vendor family.** Effort is the harness's setting, and token counts include
  the harness's own overhead.
- **Briefs, not repositories.** Cases are short facts. Real assessments read files, which is where
  small models are said to lose most.

## Results

Not yet run.
