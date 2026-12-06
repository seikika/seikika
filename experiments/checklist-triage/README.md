# Checklist triage: can a cheaper assessor answer checks well enough to triage?

**Box or tool:** this is about the box. It tests `assess calibrate` scoring of check-answering (L1)
assessors, as proposed in [inspection-programs.md](../../docs/design/inspection-programs.md) §6.1.
**SDLC layer:** maintainer. **Status:** complete. The bars and the decision rule were written before the runs started, and
committed in a1b0ac6 while they ran, before any answer was read.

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

Run on 2026-12-05. The pre-registration is in commit a1b0ac6. Each session made two
tool calls: it read the brief and wrote its answers. One small-tier check session read the brief in
two parts. Runs are in [runs/](./portal/calibration/skill-quality/runs).

**Outcome: decision rule 2, "checks add nothing".** The small tier qualified on verdicts outright.
With checks it did worse, and failed L1. The case set has a ceiling: no tier or effort fell below
0.97 on any verdict measure.

| Arm | Agreement (AC1) | Fail recall | Stability | Mean tokens | Qualified |
|---|---|---|---|---|---|
| F-high | 1.0 | 1.0 | 1.0 | 216,766 | yes |
| F-low | 1.0 | 1.0 | 1.0 | 214,723 | yes |
| M | 0.98 | 1.0 | 0.97 | 215,284 | yes |
| S | 0.98 | 0.971 | 0.97 | 226,515 | yes |

| Arm | Escalation recall | Pass escalation | Abstain | Stability | Mean tokens | Qualified |
|---|---|---|---|---|---|---|
| M-checks | 1.0 | 0.094 | 0.013 | 0.97 | 182,352 | yes |
| S-checks | 0.941 | 0.188 | 0.033 | 0.939 | 283,520 | no (recall) |

What the misses show:

1. **A check can lose what its criterion asks.** In both runs, S-checks settled `obvious-evals`, which
   the criterion fails. Its evals name `seikika validate`, so `specific-expectation` reads as
   `normal`, yet any capable agent would run that command. Every verdict arm failed the case, apart
   from one S run. The check is lossy: it accepts naming a command as specificity. Checks are only as
   good as their coverage of the criterion, and writing them is the expensive part.
2. **The checks are stricter than their criterion in two places.** Both checks arms escalated
   `tool-install` (`promise-served` read as `abnormal`, although the body serves the promise) or
   `distinct-trigger` (`cant-tell`). That is safe for triage, at the cost of pass escalation.
3. **Effort made no difference.** Frontier at low and at high effort gave identical answers.

**Cost.** The measure couldn't separate the arms. Each session processed 182k–284k tokens in all:
76k–88k written to the prompt cache, 63k–227k read back from it on later turns, and 1k–12k output.
The brief is about 6k–7k of them (an estimate from its 23–27 KB size). Almost all the rest is the
harness's own context, which every session pays whatever the model or effort. The checks brief is
longer than the verdict brief, and the small model wrote far more when answering checks, so an L1
session cost about as much as an L2 session (mid: 182k against 215k; small: 284k against 227k). Triage would add a session's overhead in front of every
escalated verdict. On these numbers, the saving available is to put a cheaper tier on the verdict,
or to batch more subjects into one session. Checks don't provide it.

*Correction, later on 2026-12-05.* This section first reported 76k–88k tokens per session. That
figure was the harness's per-session number, which turned out to be the final context size, not the
tokens processed. The run files and the tables above now carry totals summed from each session's
transcript: input and cache writes as `inputTokens`, cache reads as `cachedInputTokens`. The
conclusion is unchanged.

**Decision.** By rule 2, the next slice of the design is not worth building for `skill-quality`
briefs: neither levels of check answerers nor triage. The result doesn't reach repository-reading
assessments, where the cases are harder and the brief is the larger part of a session's tokens.
Testing those needs the held-out, owner-labelled and harder corpus of
[§6.2](../../docs/design/inspection-programs.md#62-the-benchmark-before-levels-produce-verdicts-of-record).
