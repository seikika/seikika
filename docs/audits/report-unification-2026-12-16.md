# From a report headline to a single finding

Design review for maintainers and first-time readers, 16 December 2026.
The baseline is `39b41d6c`. The evidence is the same on both sides.
Seikika for Seikika snapshot 22 and OpenFGA snapshot 10 are saved examples.
The CNCF landscape is an independent external observation from 15 December.
None of the three represents a live assessment of this branch.

## What a reader should be able to do

1. Explain how 10,293 of 11,405 passing checks coexist with a bronze repository.
2. Identify the population, a decision, the remedy and the limits of a missing guard.
3. Distinguish missing executions, pending skill reviews, exceptions and failures.
4. Find work campaigns and meta-standards and distinguish a historical design study from this build.
5. Find an unpinned dependency in OpenFGA, share one finding and return to its group.
6. Explain the Go test-command share and skips across project languages in the federation.

The baseline panel could identify the failed rule in OpenFGA. All three
auditors stopped short of verifying that a colleague could reopen the same finding.
Reconstructing the decision population required arithmetic. The internal homepage
advertised the study's task count without the failed quality verdicts.

The walkthroughs cover the overview, inventory, full report, check map, failed
decision guards, unrun CI checks, pending skill reviews, design study, campaigns
and meta-standards. The external examples add the OpenFGA overview, map, CI rules
and pin failures, then the federation overview, Go test discovery and skipped subset.
The screenshots use 1366 × 876 and 390 × 844 in both colour schemes.
The rubric and review protocol are in the [design audit skill](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/design-audit/SKILL.md).
Individual agent judgments are proxies. They cannot establish adoption, human
preference or the accuracy of a project's own engineering claims.

## Independent walkthroughs

Each triplet records three fresh reviewers in a fixed order for that column.
A score of 2 means a task took effort, 3 means it was achievable with
friction and 4 means it was effortless. Each median is per dimension.

| Dimension | Baseline | Median | First pass | Median |
|---|---|---:|---|---:|
| U1 Answer first | 3 3 3 | 3 | 4 4 4 | 4 |
| U2 Reader's language | 2 2 3 | 2 | 3 3 3 | 3 |
| U3 Recognition over recall | 2 2 2 | 2 | 3 3 3 | 3 |
| U4 Hierarchy and scent | 3 3 3 | 3 | 3 3 3 | 3 |
| U5 Data integrity | 3 3 3 | 3 | 3 3 3 | 3 |
| U6 Consistency | 2 3 2 | 2 | 3 2 3 | 3 |
| U7 Wayfinding and control | 3 3 3 | 3 | 3 3 3 | 3 |
| U8 Honest states | 3 3 3 | 3 | 3 3 3 | 3 |
| U9 Accessibility | 3 3 3 | 3 | 3 3 3 | 3 |
| U10 Density and responsiveness | 2 3 2 | 2 | 2 3 3 | 3 |
| J1 first impression | 3 3 3 | 3 | 3 3 3 | 3 |
| J2 feel of use | 3 3 3 | 3 | 3 3 3 | 3 |
| J3 progress and pride | 4 4 4 | 4 | 4 4 4 | 4 |
| J4 Voice | 2 2 3 | 2 | 3 3 3 | 3 |

| Task | Baseline | First pass |
|---|---|---|
| 1 | Success × 3 | Success × 3 |
| 2 | Success × 3 | Success × 3 |
| 3 | Success × 3 | Success × 3 |
| 4 | Success × 3 | Success × 3 |
| 5 | Partial × 3 | Success × 3 |
| 6 | Success × 3 | Success × 3 |

## Measured changes

Heights are CSS pixels for the whole overview. The other measures describe
the desktop landing page. The share of monospaced text, distinct font sizes,
hues and words above the fold describe density and visual variety.

| Report | Build | Desktop | Phone | Mono | Sizes | Hues | Words |
|---|---|---:|---:|---:|---:|---:|---:|
| Seikika | Baseline | 12,661 | 26,715 | 0.6% | 14 | 9 | 332 |
| Seikika | First pass | 1,970 | 3,921 | 0.0% | 15 | 9 | 288 |
| OpenFGA | Baseline | 7,277 | 13,208 | 0.3% | 13 | 8 | 394 |
| OpenFGA | First pass | 1,848 | 3,360 | 0.0% | 15 | 8 | 240 |
| CNCF | Baseline | 2,388 | 3,771 | 0.0% | 11 | 5 | 160 |
| CNCF | First pass | 2,388 | 3,771 | 0.0% | 11 | 5 | 160 |

## Findings and decisions

| Severity | Observation | Change in the reader |
|---|---|---|
| 3 | Nobody could confirm how to share a failed pin. | Each affected item opens Share finding. The recipient can return to the right page of the group. A stale selection reports that it is unavailable. |
| 3 | After typing in the check map at 320 px, Clear extended 11 px beyond the screen. | The search component now owns its sizing. A browser test fills and clears it at 320 px and checks focus. |
| 3 | Skill review changed from 68 of 144 to 68 of 72. Missing assessments could look like passes on the health page. | Keep the parent count beside the selected rule. Label the two units. Distinguish outstanding reviews on item dots and count only explicit passes in both briefs. |
| 2 | Readers reconstructed 231 failures plus 61 passes by hand. | Show the 292 applicable items, 648 outside the count, named decisions and the supplied remedy. This establishes which records lack a documented guard. It cannot establish that the underlying software lacks tests. |
| 2 | The weakest meta-standard appeared third under “weakest first”. | Use the same ordering for the sentence and list. Explain the tie break. |
| 2 | A perfect task count in a previous trial implied current success. | Identify the historical study at entry. Keep task counts, failed quality verdicts and study limitations together. |

### What gives the reader a sense of progress

Keep the next repository level and its ceiling next to the check count.
A maintainer can see that 10 of 13 standards reach silver, and that changing
one standard's ladder is a separate decision from passing its checks.
Give passing work equal space in the highlights and let someone inspect
the underlying records. A copied link should open the same finding without
making the recipient navigate through the whole inventory.

We left the dense inventory and advanced views available on demand. We
declined to award a single portfolio medal. One project can publish many
records, and an excluded language or an unrun job tells us little about
the quality of its source. Comparing counts across those units would give
a misleading impression of precision.

The first pass used the reader in `bed98b99`. There were no serious or critical axe nodes in the 68 baseline or 76 first-pass captures. The 320 px check was a separate interaction. All 836 Storybook views passed before the second panel.
