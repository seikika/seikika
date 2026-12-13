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
