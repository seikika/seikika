# Catalog grid on more screens

The catalog data grid (D01M8TKEN9QQQ2K44P9369Z47GJ) already lists catalog entities. This pass uses it for three other lists, and leaves the rest as disclosures or short tables. The procedure is [design-audit](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/design-audit/SKILL.md). Captures are Storybook stories at 1280×800 and 390×844, light and dark. The rubric is [references/rubric.md](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/design-audit/references/rubric.md).

## Screens considered

| Screen | Decision |
| --- | --- |
| Assessment runs | Use the grid. Grouping, columns, and a saved layout help, and the old list paged twelve rows at a time. |
| Portal search results | Use the grid. Readers group by owner or publisher and pin the entity. |
| Your teams' entities | Use the grid. One column per scorecard, weakest level first, columns can be hidden. |
| Catalog entity browser | Already on the grid. |
| Scorecard entity disclosures, catalog kind matrices, campaign gap text, a rule's failing entities | Stay as they are. Each row carries blockers, a reason, or an order that is not a column group. |
| Source maps, relationship trees, connector tables, deployment history, the rubric index | Stay disclosures or short lists. |

Two portals: Seikika for Seikika (assessment runs) and the Acme portal (search, team entities, and the empty OpenFGA assessment snapshot).

## Reader tasks

| Task | Reader | Question |
| --- | --- | --- |
| T1 | Standards owner | Which published runs failed, and who assessed them? |
| T2 | Entity owner | What is the latest result for seikika-cli on Crate design, and when was it recorded? The phone view counts. |
| T3 | Reviewer | Which runs are historical reviews, and how is a recorded result marked differently from a current pass? |
| T4 | Publisher | Which portal published the federated runs? |
| T5 | Operator | Who owns checkout, and is that ownership verified? The phone view counts. |
| T6 | Team lead | Which owned services are weakest, and which scorecard is at none? The summary must not contradict the grid. |
| T7 | New reader | Are there any assessment runs on the empty portal? |

## Scores

U1–U10 then J1–J4. S is success, P is partial, F is fail. Rounds 1 and 2 each had three auditors who saw only the captures, the tasks, and the rubric. Round 3 had one completed auditor. The other two were not waited on: the loop stopped there.

| Round | Auditor | U1–U10 | J1–J4 | T1–T7 |
| --- | --- | --- | --- | --- |
| 1 | A | 2 2 2 2 2 2 3 2 3 2 | 3 1 2 2 | S S F F S S S |
| 1 | B | 2 2 2 2 1 2 3 1 3 2 | 3 2 2 2 | S S F F S P S |
| 1 | C | 2 2 2 2 2 2 2 2 3 2 | 3 1 2 2 | S S F F S P S |
| **1 median** | | **2 2 2 2 2 2 3 2 3 2** | **3 1 2 2** | **S S F F S P S** |
| 2 | A | 3 3 3 2 3 3 3 2 3 2 | 3 2 2 2 | S S S S S S S |
| 2 | B | 3 2 3 3 3 3 3 2 3 3 | 3 0 3 2 | S S S S S S S |
| 2 | C | 3 2 3 3 3 3 3 2 3 3 | 3 2 2 2 | S S S S S S S |
| **2 median** | | **3 2 3 3 3 3 3 2 3 3** | **3 2 2 2** | **S S S S S S S** |
| 3 | C | 3 3 3 3 3 3 3 3 3 3 | 3 1 3 2 | S S S S S S S |

From round 1 to round 2, the medians that this change targets rose or held: U1, U3, U4, U5, U6, and U10 rose. U2 and U8 held. No targeted median fell. Round 3 is one auditor, so it has no panel median. All seven tasks succeeded for that auditor. `axeSeriousNodes` stayed 0 and `mobileOverflow` stayed 0. Assessment page height went from about 1280 px, with the list clipped inside the card, to about 2820 px, with the nineteen runs in the page.

## What each loop changed

**Loop 1, after round 1.** The run list claimed nineteen rows and painted about five, because the card scrolled inside a short port. Lists of thirty or fewer rows now grow with the page. Header labels stayed on one line, and the reorder and resize controls are 24 px without extra padding. Run columns sit in three contiguous bands: Run, Outcome, Recorded. The publisher column is on the first desktop screen of the federated list. Search puts the owner beside the entity, so a phone shows `group:payments` and verified. A sentence above the filters names a failing run and its assessor. The team story's scorecard levels match the owned rows, and an entity with no failing rules says "No failing rules" rather than "None". The grid status line no longer says "in the document".

**Loop 2, after round 2.** The failing sentence names the other assessor, so four more failures are not credited to Codex, and it counts current passes. A latest-result sentence puts seikika-cli, Pass, and Nov 27, 2026 on the phone. The scorecard count no longer uses "none" as a pronoun: a clear portal says "No scorecard has an entity at the none level." The team section names which services are at none and on which scorecard.

**Loop 3.** Recaptured. One auditor finished. Every task succeeded. No further edits. The loop stopped with these findings still open:

| Finding | Severity | Why it stays open |
| --- | --- | --- |
| The failing sentence names one subject and the other assessor's count, not every failing subject | 2 | The named subject and both assessors are on the first screen. Listing all five crowded the phone. |
| A historical recorded fail uses a different assessor from the current fails | 2 | The Review column and the Recorded badge already separate them. The full list shows both. |
| The capture still counts seven controls under 24 px on the run and team grids | 2 | axe reported no serious or critical target-size violations. The header controls are 1.5 rem. |
| "This browser keeps that layout" is still on search and team entities | 1 | It tells the reader the layout is saved. |
| A long entity id can break before its last letter | 2 | The cell uses the grid's existing overflow wrapping. |
| The empty assessment state has no next step | 2 | The snapshot has no rubrics to offer. The sentence already says so. |

## Metrics

Serious axe nodes: 0 on every captured story, both rounds. Sideways overflow at 390 px: 0. Monospace share stayed under 0.01.
