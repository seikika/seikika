# Round 2: real skills, three tiers, and batching

**Box or tool:** this is about the box: which assessor, at which batch size, should sign
`skill-quality` verdicts ([inspection-programs.md](../../../docs/design/inspection-programs.md) §3.9,
§6.1). **SDLC layer:** maintainer. **Status:** pre-registered. The arms, the bars and the decision
rule were committed before any session started.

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

Tokens are those the harness reports per session. Tokens per subject are the session's tokens
divided by its subjects.

## Labels

A verdict on which S5, M5 and F5 all agree becomes the label. Where they disagree, the owner labels
it, after reading the subject but not the arms' answers. The owner also labels three unanimous
verdicts, chosen by SHA-256, as a spot check. Once labelled, each subject becomes a calibration case,
and `seikika assess calibrate` scores every arm.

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

## Results

Not yet run.
