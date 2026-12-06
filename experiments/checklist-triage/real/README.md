# Round 2: real skills, three tiers, and batching

**Box or tool:** this is about the box: which assessor, at which batch size, should sign
`skill-quality` verdicts ([inspection-programs.md](../../../docs/design/inspection-programs.md) §3.9,
§6.1). **SDLC layer:** maintainer. **Status:** run; waiting for owner labels. The arms, the bars and the
decision rule were committed in cbba174, before any session started.

Round 1 ([../README.md](../README.md)) hit a ceiling on short-fact cases. Every tier qualified, and
harness context was about 90% of every session's tokens. This round asks two questions.

1. **Gap.** On real skills that need the repository read, does a cheaper tier miss what the
   frontier tier finds?
2. **Batching.** How much does assessing several subjects in one session save per subject, and
   does it cost accuracy?

## Subjects

20 skills from `plugins/seikika-operator/skills/` at commit 584cdc4, listed in
[subjects.yaml](./subjects.yaml). Four are the skills already assessed in `.seikika/`. The other 16
are the first by the SHA-256 of their name. The order is by SHA-256 of `order:` plus the name.
Batches of 5 take consecutive subjects in that order.

## Arms

Each session is a fresh subagent given [brief.md](./brief.md) and its subjects. It may read the
repository and run `--help`. It may not open other assessors' verdicts, calibration cases, this
experiment or git history. Its transcript is checked for those paths afterwards, and a session that
opened one is excluded.

| Arm | Tier | Effort | Subjects per session | Sessions | Used for |
|---|---|---|---|---|---|
| S5 | small | default | 5 | 4 | gap, labels, batching |
| M5 | mid | default | 5 | 4 | gap, labels |
| F5 | frontier | low | 5 | 4 | gap, labels |
| S1 | small | default | 1 | 5 (the first five subjects) | batching cost only |
| S20 | small | default | 20 | 1 | batching |
| F20 | frontier | low | 20 | 1 | batching |
| M20 | mid | default | 20 | 1 | batching (addendum 2) |

Tokens are those the harness reports per session. Tokens per subject are the session's tokens
divided by its subjects.

## Labels

A verdict on which S5, M5 and F5 all agree becomes the label. Where they disagree, the owner labels
it, after reading the subject but not the arms' answers. The owner also labels three unanimous
verdicts, chosen by SHA-256, as a spot check. Once labelled, each subject becomes a calibration case,
and `seikika assess calibrate` scores every arm:
`python3 experiments/checklist-triage/real/make_cases.py`, then
`seikika assess calibrate experiments/checklist-triage/real/portal`.

## Bars (set before the runs)

| Question | Bar |
|---|---|
| Gap | A gap exists if S5 or M5 misses the rubric's bars (AC1 ≥ 0.6, fail recall ≥ 0.7) against the labels while F5 meets them, or trails F5's AC1 by 0.15 or more |
| Batching, cost | Worth it if S5's tokens per subject are at most half of S1's |
| Batching, accuracy | Holds if, for each tier, the 20-subject arm's AC1 and fail recall are each within 0.1 of its 5-subject arm |

## Decision rule (set before the runs)

1. **No gap, and batching holds** → propose one policy for `skill-quality`: the cheapest tier that
   qualifies, at low effort, batched at the largest size that held. This is a decision file the owner
   accepts or rejects. §3.3–3.7 of the design would be withdrawn.
2. **A gap** → the §6.2 benchmark runs on the subjects where it appeared. Checks are written, if at
   all, only for those criteria and from those misses.
3. **Batching fails on accuracy** → the batch size drops to the largest that held, and nothing
   larger is recommended.

## Limitations, known before the run

- **One vendor family.** Unanimous labels can share a blind spot. The spot check samples three of
  them, which can reveal such a blind spot but cannot bound its rate.
- **Size.** 20 subjects and 80 verdicts per arm. S1 covers only five subjects, so batching's
  accuracy is measured between 5 and 20, not from 1.
- **The subjects aren't held out from the rubric's authors.** The four assessed skills were edited to
  pass, so they may be easier than the rest.
- **Run order.** Sessions share a machine and run concurrently. Nothing they write is visible to
  another session.

## Addendum: repeat runs (registered before they ran)

The first runs gave every arm one run. `assess calibrate` needs two to measure stability, and its
bar (≥ 0.85) is part of qualifying. Without a repeat, a difference between batch sizes can't be told
apart from run-to-run noise. So S5, M5, F5, S20 and F20 each run once more, as before, in fresh
sessions: 14 sessions. S1 isn't repeated. The repeats don't change the labels, which come from the
first S5, M5 and F5 runs only. Each arm is then scored on both runs, with the bars above plus
stability ≥ 0.85. A batching difference counts only where it exceeds the arm's own run-to-run
disagreement.

## Addendum 2: the mid tier at 20 (registered before it ran)

The runs below show the mid tier answering like the frontier tier at 5 subjects per session, and the
frontier tier holding at 20. The mid tier was never run at 20, yet that's the arm most likely to be
proposed as the policy. So M20 runs twice, in fresh sessions, with the same brief and prompt as F20,
at the mid tier's default effort. Neither run's answers are read before both finish.

| Question | Bar |
|---|---|
| Stability | M20's two runs agree on ≥ 0.85 of the 80 verdicts |
| Batching, before labels | Each of the four M20 – M5 pairings agrees on at least M5's own stability minus 0.05: 69 of 80 verdicts |
| Batching, after labels | As in the bars above: M20's AC1 and fail recall are each within 0.1 of M5's |
| Cost | Reported relative to F5, as below |

M20 doesn't change the labels. It's scored with the other arms once they exist.

## Addendum 3: two adjudicators beside the owner (registered before they ran)

The owner labels on a phone, so the 23 items in [labels.yaml](./labels.yaml) move to a swipe page:
pass, fail, unsure, or skip. Two adjudicators label the same 23 items first, to show whether the
owner's time is needed at all.

- **Adjudicators.** Two fresh sessions, one frontier-tier and one mid-tier, each at its default
  effort. Each gets [adjudicate.md](./adjudicate.md): the brief's criteria, the 23 items, and the
  brief's rules on what not to open. The rules also forbid `docs/research-log/`. Neither sees an
  arm's answers, which items were disagreements, or the other adjudicator's labels. Their transcripts
  are checked like the arms'.
- **Owner blind to them.** The page shows an item's adjudicator labels and reasons only after the
  owner has swiped it. The owner can't change a label once it's revealed.
- **Labels.** Each item's label is the owner's, where the owner gave one. A skipped item takes the
  adjudicators' label where the two agree. Otherwise it's left out of scoring and reported as left
  out. `unsure` is a label, not a skip.
- **Can the adjudicators stand in for the owner?** Measured on the items the owner labelled. In later
  rounds, a pair of adjudicators may replace the owner if both hold: (1) where the two agree, they
  match the owner on all but at most one item; (2) they agree with each other on at least 70% of the
  items. With 23 items this can reject the pair, but it can't show the pair is reliable. It decides
  only who labels next time.

## Results

**Status: closed without an accuracy score.** Cost and stability were measured, M20 included. The
owner stopped labelling after six items and concluded that the rubric, not the assessors, is the
problem. See [the owner's labels and what they showed](#the-owners-labels-and-what-they-showed).
The 19 sessions ran on 2026-12-05. Their transcripts were checked: no session opened a forbidden
path or wrote outside its answer file. Two small-tier sessions each made one stray call to a
messaging tool, which the harness denied. The runs are in [runs/](./runs). Don't open them before
labelling.

### Batching cost (bar met)

The pre-registered measure was "the tokens the harness reports per session". That turned out to be
each session's final context size, so the table also gives the total processed, summed from the
transcripts. The bar holds on both: S5 costs 0.25× S1 per subject on the first measure and 0.39× on
the second.

| Arm | Sessions | Final context / subject | All tokens / subject | Uncached + output / subject | Output / subject |
|---|---|---|---|---|---|
| S1 | 5 | 80,318 | 511,152 | 85,346 | 5,459 |
| S5 | 4 | 20,307 | 201,909 | 23,667 | 3,445 |
| S20 | 1 | 6,190 | 51,919 | 7,397 | 1,217 |
| M5 | 4 | 16,095 | 95,364 | 16,524 | 626 |
| F5 | 4 | 15,488 | 86,145 | 15,949 | 470 |
| F20 | 1 | 5,193 | 48,969 | 5,618 | 427 |
| M20 | 1 | 5,513 | 47,829 | 6,107 | 596 |

"All tokens" counts cache reads, which are priced at a fraction of input. "Uncached + output" is
input plus cache writes plus output. Every session first writes a base context of about 70k tokens
that has nothing to do with the subjects. Batching 20 cuts the uncached cost per subject by about
11× for the small tier.

The small tier isn't cheaper in tokens. It took about twice the turns of the frontier tier at batch
5, and wrote about seven times its output at batch 5 and three times at batch 20. Any saving comes from its per-token price.

**Cost per subject at list prices.** Each API message of every session (both runs) is priced at its
tier's list rates on 2026-12-05: input, cache writes, cache reads and output each at their own rate,
and the small tier's higher rate for prompts over 100k tokens. The figures are relative to F5, and
hold within 0.02 whether cache writes are priced at the 5-minute or the 1-hour rate.

| Arm | Cost per subject, relative to F5 |
|---|---|
| F5 | 1.00 |
| M5 | 0.53 |
| F20 | 0.37 |
| M20 | 0.24 |
| S1 | 0.16 |
| S5 | 0.08 |
| S20 | 0.05 |

Batching moves cost about as much as the tier does. The frontier tier at 20 subjects per session
costs less per subject than the mid tier at 5, and its stability met the bar, at 0.85 exactly. Prices change; the token
table above is the durable record.

### Agreement between arms (before labels)

| Pair | Same verdict |
|---|---|
| M5 – F5 | 72 / 80 |
| S5 – M5 | 68 / 80 |
| S5 – F5 | 60 / 80 |
| F20 – F5 (batching, frontier) | 71 / 80 |
| S20 – S5 (batching, small) | 65 / 80 |
| S1 – S5 (five subjects) | 13 / 20 |

Fail verdicts out of 80: S5 32, S20 23, M5 21, F20 18, F5 13. The tiers disagree on 20 of the 80
verdicts, and 10 of those are `routes-precisely`. No arm ran twice in the same configuration, so the
S1 – S5 row (65% on five subjects) is the only hint of the small tier's own run-to-run noise. Whether
more fails means more found or more false alarms is what the labels decide.

### Stability and tiers, from the repeat runs (before labels)

Same verdict between an arm's two runs, out of 80. Stability is that share, and calibrate's bar is 0.85:

| Arm | Stability | Fails, run 1 → run 2 |
|---|---|---|
| S5 | 73 (0.91) | 32 → 30 |
| M5 | 73 (0.91) | 21 → 18 |
| F5 | 71 (0.89) | 13 → 21 |
| S20 | 66 (0.83, below the bar) | 23 → 24 |
| F20 | 68 (0.85, at the bar) | 18 → 12 |
| M20 | 71 (0.89) | 15 → 17 |

Agreement across arms, over the four pairings of their runs:

| Pair | Same verdict | Compared with each arm's own stability |
|---|---|---|
| M5 – F5 | 71–77 | Within noise: the mid tier answers like the frontier tier |
| S5 – F5 | 60–70 | Below both arms' stability: the small tier differs from the frontier tier |
| S5 – M5 | 65–71 | Below both |
| F20 – F5 | 69–74 | Within noise: batching 20 changed nothing measurable for the frontier tier |
| M20 – M5 | 71–73 | Within noise: batching 20 changed nothing measurable for the mid tier |
| M20 – F5, F20 | 70–75 | Within noise |
| S20 – S5 | 65–70 | Below S5's stability, and S20 is itself below the bar |

The frontier tier's fail count swung from 13 to 21 between two identical runs, so fail counts from a
single run say little. Before any label, two conclusions hold: the mid tier is interchangeable with
the frontier tier on this rubric, and 20 subjects per session costs the small tier stability. Which
tier is *right* where the small one differs is what the labels decide.

### Addendum 2 result: the mid tier holds at 20

Both runs were checked like the others: neither opened a forbidden path, and each wrote only its
answer file. Both label-free bars are met. M20's two runs agree on 71 of 80 verdicts (0.89, bar
0.85). Each of the four M20 – M5 pairings agrees on 71–73, against the bar of 69. M20 also agrees
with each frontier run on 70–75, within either tier's noise. At 0.24 of F5's cost per subject, it's
the cheapest arm that answers like the frontier tier. The bar after labels is still to be scored.

### Assessor sessions reach for tools they weren't given a reason to use

Six sessions made a call to a session-management tool: messaging another session, archiving a
session, or a mistyped hand-back. All six were small-tier: 6 of 19 small-tier sessions across both
rounds, against 0 of 26 mid and frontier sessions. The harness denied every one. Each used a
placeholder session id, so nothing was reachable. An assessor should run with only the tools its
brief needs: read, `--help`, and writing its own answer file.

### The owner's labels and what they showed

The owner answered the first six items on the swipe page ([labels.yaml](./labels.yaml)). They gave
one pass and two unsures, then skipped three. They stopped there, and judged that the rubric itself
was at fault: its criteria are like asking a code reviewer "will this compile and work as
expected". A reader can guess, but the compiler and the tests prove it.

**The pre-registered accuracy bars are not scored.** 17 items have no label, so `make_cases.py`
stops as it was written to. The gap and batching-accuracy questions stay open, and the decision
rule's branch 1 (one assessor policy for `skill-quality`) does not apply, because the rubric is
withdrawn from that question.

**Addendum 3, on the three items the owner answered:**

| Item | Owner | Frontier adjudicator | Mid adjudicator |
|---|---|---|---|
| add-permission / forbids-the-shortcut | pass | pass | pass |
| add-permission / routes-precisely | unsure | fail | pass |
| add-permission / steps-reach-outcome | unsure | fail | fail |

The adjudicators agree on two of these items. They match the owner on one, which is within the
"all but at most one" allowed. They agree with each other on 17 of 23 items (74%, bar 70%). Both
bars hold, so by the rule the pair may label in the owner's place next time. Two comparable items
can't show that the pair is reliable, as the addendum said. Of the three skipped items, both
adjudicators fail add-scorecard / steps-reach-outcome, so it takes that label. They split on the
other two, which are left out.

**Running the commands settled what the readers disagreed on.** Both adjudicators failed
steps-reach-outcome on add-permission and add-scorecard, and the owner was unsure. Running the
commands settles the facts they cited:

| The skill says | What running it shows |
|---|---|
| "Run `plan`" (both skills) | `seikika plan .seikika` exits 2: `the following required arguments were not provided: --base <BASE>` |
| Read the plan's "Declassifications" section (add-scorecard) | `seikika plan --local --base …` prints sections for scorecards, fields and access, and none for declassifications (`crates/seikika-derive/src/plan.rs`) |
| A large loss "trips the `authzLoss` gate" (add-permission) | No `authzLoss` appears in `crates/` or `docs/v1-spec.md` |

That is the owner's point in small. Each verdict that readers split on, and that the owner could
only be unsure of, depends on a fact a run can check. Across the tiers the split was largest on
`routes-precisely` (10 of the 20 disagreements). A trigger eval settles that by running: give an
agent the siblings' tasks and see which skill it loads. `steps-reach-outcome` and
`evals-discriminate` are settled by running the skill's evals with and without the skill.

**What came of it.** `rubric-quality/needs-judgement` moved to revision 2, which fails a criterion
that asks an assessor to predict what a run could show
([D01M960H1N0PSBTJ428TSZG1PFF](../../../docs/decisions/D01M960H1N0PSBTJ428TSZG1PFF.md),
meta-standards B11). An independent assessor then failed `skill-quality` on `needs-judgement`,
`answerable` and `stable-subject`, citing this round's splits. The proposed replacement is to run the
evals ([skill-standards.md §6](../../../docs/design/skill-standards.md)). The cost and stability
results above still hold for any rubric with judgement-only criteria. The swipe page is kept as a
pattern ([decision-pages.md](../../../docs/design/decision-pages.md)).
