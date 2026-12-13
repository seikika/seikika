# Which problem would the report send us to fix?

On 13 December 2026 we rebuilt the self-report at 5726b780 before changing the
portfolio. This is the Pages and ratchet scope. Runner and GitHub Actions were
skipped. That leaves 80 crate outcomes and 132 workflow outcomes unknown. Snapshot
22 is a portal label, so it cannot by itself identify a comparable revision.

## Triage by consequence

| Question | What the 80 scorecards actually said | Investment |
| --- | --- | --- |
| Is the report safe to ship? | The baseline had no regressions. PR 685 was red on UI timing, a broken destination check, lint and a CodeQL alert. | Keep release checks separate. A stable debt count says nothing about these failures. |
| Would another reader get an accurate answer? | [The last panel](reader-journeys-2026-12-13.md) completed 15 tasks but identified three major defects. The scorecards for Storybook readiness and skills cannot show this. | Show the study with scope, adverse outcomes and links. Preserve its failed verdict after a repair. |
| Is an engineering choice at risk? | 231 of 299 decisions lacked a guard. 68 were named by 129 records, including two declarations of no protection. Existence could count as success even when no breach could be caught. | Separate historical triage, current obligations, supersession and the integrity of actual checks. Never mass-create exceptions or infer retirement from age. |
| Can an agent accomplish its task? | 20 of 73 skill files earned gold. Of the 70 skill review failures, 69 were missing or stale reviews. Only one reported a gap. An absent review earned the no-gaps point. 52 files lacked three eval cases. | File quality, review quality, observed task success and causal benefit need different evidence. Exercise the procedure on a fresh target, preserve failures and invalidate on edits. |
| Can we trust the remaining rankings? | 285 open finding checks, 215 field failures, 185 scorecard review failures and 105 rule failures overlap. A missing review can fail several conditions. | Drill into subjects and reasons. Do not estimate effort from the sum or blend meta-health into work. Next review the 54 open-finding failures on scorecards for duplicates and stale judgments. |

A new visitor should be able to get from the headline to a rule, a related entity
and an action without knowing the repository. A returning maintainer should be able
to save that route, compare two explicitly named revisions and tell a changed rule
from a changed result. Use an external project first in walkthroughs. Keep the
project's own assessment available for scrutiny.

## Acceptance tasks fixed before implementation

1. On OpenFGA identify the largest failure queue and distinguish an unrun check from a failure.
2. Follow one visible relationship, state its direction and get back to the starting entity.
3. Name an unfinished campaign, how many subjects must change to hit its target and which ones remain.
4. Save a working view, reopen it, and explain what is local and what travels with a link.
5. Compare two measurements. Identify a change or correctly withhold a comparison and explain why.
6. On Seikika find the product study, its audience and a reason to withhold a claim of excellence.

Success requires the correct scope and a traceable answer. A guessed reason, lost
selection or inference about a hidden relationship is a miss. Report unsuccessful
attempts and score usability and delight separately.

### Report skill exercise

At 5726b780 the maintainer agent followed the operator report skill for a Pages
rebuild. The expected result was agreement between the verdict and the two skipped
connector populations in the web report. This was a first-party exercise.

```sh
seikika report .seikika --skip runner,github-actions --baseline .seikika/results.json -o web --out /tmp/next/before
```

```text
baseline: no regressions; 212 rule outcome(s) unknown (excused by --skip, or not gating), not compared
not checked: --skip github-actions leaves 132 rule outcome(s) unknown in maintainer-ci-reliability, maintainer-ci-speed
not checked: --skip runner leaves 80 rule outcome(s) unknown in maintainer-crate
coverage maintainer-python: complete (160/160 expected subjects evaluated)
```

## Did the five investments help a reader?

The same [six tasks](evidence/portfolio-2026-12-13/tasks.txt) went to two
independent panels of three agents. The first used the rendered reports from
the [earlier reader audit](reader-journeys-2026-12-13.md). The second used
the OpenFGA and Seikika reports prepared for 1bcb5246. Each reviewer saw
desktop and mobile images, the [rubric](evidence/portfolio-2026-12-13/rubric.md),
print output and measurements. They drove a real browser through a numbered
list of controls for up to 30 actions. No reviewer saw another review.
Each panel followed a passing run of 836 local story views. The local browser
missed an overflow that the CI browser reported. The study is evidence of a
particular build, environment and task set.

| Task | First panel | Second panel | What the task established |
| --- | --- | --- | --- |
| T1 | 3/3 | 3/3 | Count CI security failures separately from skipped checks |
| T2 | 3/3 | 3/3 | Trace one edge and return, with some difficulty matching names |
| T3 | 3/3 | 3/3 | Find the target gap and the remaining subjects |
| T4 | 0/3 | 3/3 | Save and reopen one working view. Other filters could still disappear |
| T5 | 3/3 | 3/3 | Decline an unsupported trend. This does not establish successful file import |
| T6 | 1/3 | 3/3 | Find the previous study and explain why excellence is unproven |

13 of 18 attempts succeeded before the changes, with five partial answers.
All 18 succeeded in the second panel. The report data also changed between
panels. This descriptive result cannot establish causation or predict adoption.
The second panel reviewed the earlier five-task study in the product. The
publication now presents this six-task study, so it cannot certify itself.

### Median scores and independent verdicts

Wayfinding rose from 2 to 3 and honest states from 3 to 4. Consistency and
density stayed at 2. No delight median moved. All scores use a 0–4 scale.

| Reader | U1 | U2 | U3 | U4 | U5 | U6 | U7 | U8 | U9 | U10 | J1 | J2 | J3 | J4 | T1 | T2 | T3 | T4 | T5 | T6 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Rail | 3 | 3 | 3 | 3 | 3 | 2 | 2 | 3 | 3 | 2 | 3 | 3 | 3 | 3 | success | success | success | partial | success | partial |
| Clay | 3 | 3 | 3 | 3 | 3 | 3 | 2 | 3 | 3 | 2 | 3 | 3 | 4 | 3 | success | success | success | partial | success | partial |
| Elm | 4 | 3 | 3 | 3 | 3 | 2 | 2 | 4 | 3 | 2 | 3 | 3 | 4 | 3 | success | success | success | partial | success | success |
| Median | 3 | 3 | 3 | 3 | 3 | 2 | 2 | 3 | 3 | 2 | 3 | 3 | 4 | 3 | — | — | — | — | — | — |
| Sand | 3 | 3 | 3 | 3 | 4 | 2 | 3 | 4 | 3 | 2 | 3 | 3 | 4 | 3 | success | success | success | success | success | success |
| Peak | 3 | 3 | 3 | 3 | 3 | 3 | 2 | 4 | 3 | 2 | 3 | 3 | 4 | 3 | success | success | success | success | success | success |
| Iris | 3 | 3 | 3 | 3 | 3 | 2 | 3 | 4 | 3 | 2 | 3 | 4 | 3 | 3 | success | success | success | success | success | success |
| Median | 3 | 3 | 3 | 3 | 3 | 2 | 3 | 4 | 3 | 2 | 3 | 3 | 4 | 3 | — | — | — | — | — | — |

Read the [ratings and findings](evidence/portfolio-2026-12-13/comparison.json),
[interaction record](evidence/portfolio-2026-12-13/quality.json) and three
verification results. [Design comparison](evidence/portfolio-2026-12-13/design-panel.json)
failed on three major findings. [Experience quality](evidence/portfolio-2026-12-13/experience-quality.json)
also failed the minimum usability threshold. [Product excellence](evidence/portfolio-2026-12-13/product-excellence.json)
additionally lacks reader benefit evidence and an interaction median of four.
The action traces use the reviewer names. Render manifests identify the inputs
by digest. The screenshots and HTML are kept in the review handoff.

### Repair priorities

| Priority | Observed cost | Repair and remaining test |
| --- | --- | --- |
| 1 | Sand 15–16 had to guess which incoming workflow matched a filename | Show the name with the path and carry the chosen source into the map. Verify an edge outside the first three |
| 1 | Peak 26–30 saved one search result and got nine back | Keep campaign search and standing in the saved address. Open another view and return |
| 1 | Iris 29–30 saw twelve mixed campaign ratings after choosing from nine work campaigns | Lead with goal progress, separate quality and return to the correct campaign list |
| 2 | Mobile navigation and the number of competing choices still push actions down | Test a compact first screen with first-time readers before changing navigation across reports |
| 2 | T5 can succeed without comparing two real files | Require a supplied earlier snapshot in the next study and check correct classification of a changed rule |

Browser checks can establish that each control works after a repair. Keep the
adverse ratings until independent readers have tested those changes. For the
next study, measure how quickly a maintainer gets to a correct decision, include
wrong turns and compare with their normal review process.
