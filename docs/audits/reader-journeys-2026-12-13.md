# From a meeting question to a repair

**Give each reader a starting decision and let them switch jobs.** A person briefing a
meeting needs one sheet. A lead needs a ranked queue. An engineer needs the rule, the
observations and a way back after opening an item. They can use the same report.
[The decision](../decisions/D01M9R2YQ71SVAFYARSECDSPJN8.md) changes the provisional home
ordering for scored reports. The calculation stays in the shared renderer.

## Scope and evidence

The design surface census uses the report Storybook, the authenticated app, the site
route manifest, the documentation entry points and the verification handbook. A story
is a rendered case, so a count of stories is neither a count of products nor proof of
task success. The [survey](evidence/reader-journeys-2026-12-13/survey.json) captures
27 desktop cases during the second design pass. The first headings, number of visible
links and document height are clues for inspection. A long page can be appropriate.

The [reader tasks](evidence/reader-journeys-2026-12-13/tasks.txt) and [anchors](evidence/reader-journeys-2026-12-13/rubric.md)
were fixed before the first panel. Reviewers used the same historical OpenFGA #10 and
Seikika #22 fixture data, screenshots at 1280 and 390 pixels in light and dark,
searchable print text and independent Chromium sessions. Each had 24 actions across
five tasks. They saw rendered controls and responses without source, other reviews or
the design hypothesis. The trace files retain the action, URL and a short text excerpt.
They establish navigation, not the reader's private thought process. The reviewers
are agent simulations. The panels are small and the fixture pair was chosen deliberately.

## Where to spend design time

Prioritize reversals of a decision, then a blocked handoff, repeated detours and
presentation. Prefer changes in shared surfaces when the same failure reaches several
roles. A screenshot alone can suggest a risk. Require a failed task or a reproduced
contradiction to call it a defect.

| Priority | Reader and trigger | Evidence and decision | Action or next test |
|---|---|---|---|
| 0 | Maintainer deciding if a workflow passed | Two passes and five unrun checks could read as all pass. | Fixed the shared single and grouped tally. Keep waivers and pending reviews outside explicit passes. |
| 0 | Lead assigning work | Ranking by lowest level puts 23 panic files ahead of six workflows. Counting failed checks puts CI security first with 28. | Shipped count sorting and a matrix with labelled cells. Fill intensity shows the share within each row. |
| 0 | Executive briefing a meeting | All three baseline readers failed the one-page handoff. Profile coverage could be mistaken for health. | Shipped a scoped first number, outstanding evidence, active campaign status, three largest counts, one next investigation and a print edition. |
| 0 | Maintainer interrupted by review | Back discarded a rule when the catalog embedded its own scorecard. | Preserved the query. The new map also retains the active outcome, rule and page. Opening arbitrary native disclosure rows is still transient. |
| 1 | Visitor using a second repository | Two baseline reviewers could not verify the largest work queue separately from meta checks. | Kept catalog search and a direct inventory link. Explicitly label the work scope and offer meta-standards separately. |
| 1 | New operator or public visitor | The unscored fixture put inventory ahead of setup. The public catalog rendered singular counts as plurals. | Promoted first-run guidance and fixed the counts. Keep public catalogs free of private check summaries. |
| 1 | Signed-in owner or guest | The Acme home showed 1 of 1 passed while a separate status still needed attention. | Put active campaign standing beside outcomes. Test the next handoff from the selected campaign to its owner. |
| 1 | Reviewer assessing a historical judgement | Failed review, missing references, rubric and federated run stories exercise different evidence states. | Next replay a stale rubric against a new edition. Require the reviewer to identify which evidence can still count. |
| 1 | Operator with interrupted dispatch | The static action shell looks similar before and during an uncertain dispatch. A screenshot cannot establish safe retry. | The keyboard replay reached the correct target history at both widths. Test two similar submissions against an actual run store before claiming duplicate prevention. |
| 1 | Team lead tracing ownership | Parent and restricted views share the same opening headings. The schema map and observed workflow map answer different questions. | Linked both journeys in the review board. Test whether a lead can name the visible source without inferring absent relationships. Keep the existing graph for real edges. |
| 2 | Standards steward | Meta health already explains well-formedness. Standard decisions show issuer and revision. | Trace one exception from assignment to the right appeal reviewer. Keep this separate from work success. |
| 2 | Initiative sponsor | Tracks rank share at the top level. Campaigns name goals. An unmeasured comparison already withholds a winner. | Try a named remaining-work list for one nearly complete goal. Avoid a trend until two comparable snapshots exist. |
| 2 | Contributor exploring a crate | The explorer includes a selected item, catalog and detail in a long workspace. | Test returning from the dependency graph to a scoped search before adding another navigation mode. |
| 2 | First web visit, CLI reader or package author | The home links the quickstart, report and portable standard. The CLI and package stories are searchable reference entry points. | Linked the latter in the board. Test going from a copied command to the first meaningful report in a clean checkout. Source inventory only for the public landing page. |
| 2 | Handbook reader or integration author | The site exposes separate handbook and verification routes. The obligation projection already distinguishes evidence states. | Replay a clause change across both surfaces and a downstream consumer. No claim of adoption from discoverability alone. |

The design system, typography, branding, component states and the review board receive
rendering checks. The board now connects six journeys to 48 examples. Its scenario
list is a curated sample. The highest priority unresolved experiment is
recovering an uncertain request when several runs look alike.

### A separate recovery lap

In the hosted fixture the first submission received a receipt. A second received a
503 response. The prior receipt disappeared and the view withheld Submit. At both
widths, Enter on the history link opened the run list scoped to `service:checkout`.
[The probe](../../npm/report-ui/scripts/probe.mjs) now checks this through the
destination. It passed in both colour schemes at both widths. The fixture returns a
fixed run list and cannot prove server-side deduplication or the second run's identity.
Use two similar intents, lose one acknowledgement, then ask an operator to reconcile
the request with one real record before deciding whether to resubmit.

## What changed in the evidence

| Snapshot | Passed | Failed | Not run | Not assessed | Waived | Total | A4 pages before → after |
|---|---:|---:|---:|---:|---:|---:|---:|
| OpenFGA #10 | 1,141 | 97 | 66 | 0 | 0 | 1,304 | 8 → 1 |
| Seikika #22 work | 10,293 | 786 | 206 | 119 | 1 | 11,405 | 15 → 1 |

For each applicable scorecard, count a rule once per item. Exclude comparisons and
skips. An unassessed judged pass is pending. The existing level policy can accept
a waiver. The brief separates that exception. A team with more files can dominate
the fraction. Use the count to size a queue and read the evidence before judging risk.
The largest Seikika queue is Decisions with guards at 231. The numbers describe
the frozen fixtures, not the current branch or a trend.

Both PDFs were rendered by Chromium at A4 with backgrounds enabled. The new page
is a brief, so it deliberately omits inventory and interactive controls. Other
views keep their print layouts. Very long custom titles, host chrome or another
paper size can change pagination. The overview itself grew by one summary.
The experiment traded document length for earlier access to the answer.

## How to reproduce

Use the pinned report workspace. Run its TypeScript check and Node test suite.
Build Storybook and run its probe. The OpenFGA map and evidence stories exercise
the question about volume. The Seikika evidence story opens page two. Open the
standalone reports with the same fixture JSON, print Overview, then follow the
[task sheet](evidence/reader-journeys-2026-12-13/tasks.txt). Activate the first
map cell, choose Pinned to SHA, open an affected workflow and go Back. Compare
the rule, list and evidence after reload. See the [regression checks](../../npm/report-ui/scripts/briefing.test.mjs)
and [review board](../../npm/report-ui/stories/review-map.json).

## Read the screens

| View | Before | After | Report words in the first screen | Full page height in CSS pixels |
|---|---|---|---:|---:|
| OpenFGA desktop | [Inventory](evidence/reader-journeys-2026-12-13/before-openfga-1280-light.png) | [Brief](evidence/reader-journeys-2026-12-13/after-openfga-1280-light.png) | 252 → 216 | 6,864 → 7,170 |
| OpenFGA phone | | | 111 → 62 | 12,566 → 13,018 |
| Seikika desktop | | | 292 → 258 | 12,193 → 12,566 |
| Seikika phone | [Inventory](evidence/reader-journeys-2026-12-13/before-s4s-390-dark.png) | [Brief](evidence/reader-journeys-2026-12-13/after-s4s-390-dark.png) | 104 → 62 | 25,941 → 26,472 |

The [visual counts](evidence/reader-journeys-2026-12-13/variety.json) count words in visible
text nodes intersecting the first viewport of the report body in light mode, excluding
the navigation. Text can straddle the fold. Desktop type sizes rose from four to seven
on each report. Mobile stayed at four. No measured body text used monospace. Distinct
text colours ranged from three to four. These counts describe hierarchy and density.
They carry no points.

[Story checks](evidence/reader-journeys-2026-12-13/probes.json) passed in 812 baseline
views and 836 revised views. The added scenarios exercise the matrix, rule details,
pagination, incomplete evidence and saved selections. The independent recovery
assertion passed in four more replays of an existing story. There were zero serious
axe findings or horizontal overflow in the sampled [home captures](evidence/reader-journeys-2026-12-13/after-metrics.json)
or [16 detail captures](evidence/reader-journeys-2026-12-13/journeys.json). Earlier in the
iteration the phone cell labels and accessible names disagreed. Using real label
text for the link corrected the mismatch.

| [Compare counts by outcome](evidence/reader-journeys-2026-12-13/map-1280-light.png) | [Open the rule and observations](evidence/reader-journeys-2026-12-13/tree-1280-light.png) |
|---|---|
| ![Ten work scorecards, with CI security first at 28 failures](evidence/reader-journeys-2026-12-13/map-1280-light.png) | ![The selected rule, suggested repair and affected workflows](evidence/reader-journeys-2026-12-13/tree-1280-light.png) |

## Blind panels

Nine of 15 attempts succeeded on the original reports. All 15 succeeded on the
revision. The biggest change was the meeting handoff. Nobody could hand off the
original as one page. All three reviewers could do so on the revision. Finding the
right queue **and** switching to inventory on a second portal went from one success
to three. Finding a repair and returning went from two to three. Both rounds got the
meeting figure and the largest queue right on all attempts.

The first three reviewers saw the original. Three fresh reviewers saw the revision.
[Task IDs](evidence/reader-journeys-2026-12-13/tasks.txt) describe five decisions and
[the 0–4 anchors](evidence/reader-journeys-2026-12-13/rubric.md) define each column.
Partial answers do not count as successes.

| Reader | U1 | U2 | U3 | U4 | U5 | U6 | U7 | U8 | U9 | U10 | J1 | J2 | J3 | J4 | T1 | T2 | T3 | T4 | T5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Dune | 1 | 2 | 2 | 2 | 2 | 2 | 2 | 1 | 3 | 2 | 2 | 2 | 3 | 3 | success | success | success | fail | partial |
| Ocean | 1 | 3 | 2 | 2 | 2 | 2 | 2 | 1 | 3 | 2 | 3 | 2 | 3 | 3 | success | success | partial | fail | success |
| Lake | 1 | 3 | 2 | 2 | 2 | 2 | 2 | 2 | 3 | 2 | 3 | 2 | 3 | 3 | success | success | success | fail | partial |
| Median | 1 | 3 | 2 | 2 | 2 | 2 | 2 | 1 | 3 | 2 | 3 | 2 | 3 | 3 | — | — | — | — | — |
| Pine | 4 | 3 | 3 | 3 | 3 | 2 | 3 | 3 | 3 | 2 | 3 | 3 | 3 | 3 | success | success | success | success | success |
| Birch | 4 | 3 | 3 | 3 | 4 | 3 | 3 | 4 | 3 | 3 | 3 | 3 | 3 | 3 | success | success | success | success | success |
| Cedar | 4 | 3 | 3 | 3 | 4 | 2 | 4 | 3 | 3 | 3 | 3 | 4 | 3 | 3 | success | success | success | success | success |
| Median | 4 | 3 | 3 | 3 | 4 | 2 | 3 | 3 | 3 | 3 | 3 | 3 | 3 | 3 | — | — | — | — | — |

[Eight of 14 medians improved](evidence/reader-journeys-2026-12-13/medians.json).
None declined. Answer first rose from 1 to 4 and data integrity from 2 to 4.
Feel of use rose from 2 to 3. All four delight medians reached 3, one step below
effortless. Consistency stayed at 2.

**The revision failed all three assessments.** The [paired evidence](evidence/reader-journeys-2026-12-13/comparison.json)
and [second panel](evidence/reader-journeys-2026-12-13/quality.json) preserve what the
reviewers saw. Five major reports covering three distinct problems blocked the
[comparison](evidence/reader-journeys-2026-12-13/design-panel.json). Consistency also
missed the [experience floor](evidence/reader-journeys-2026-12-13/experience-quality.json).
[Excellence](evidence/reader-journeys-2026-12-13/product-excellence.json) additionally
requires effortless use and observed human benefit. These simulations establish
neither adoption nor a time saving in the field.

### What changed after scoring

| Reproduced defect | Change and replay |
|---|---|
| All three reviewers saw a high-severity finding with a narrower remedy. | [Corrected the GitHub Actions guidance](evidence/reader-journeys-2026-12-13/repaired-rule.png) at the package source. Checked all 11 package fixtures and the published guide. The example downloads use the corrected guidance over the frozen measurements. |
| The 19 bronze crates without assessments opened a different population. | [Keep the evidence state in the URL](evidence/reader-journeys-2026-12-13/repaired-cohort.png). Cards, Grid and reload all returned 19. Clearing returned all 40. |
| A provisional rating lost its qualification in Grid. | Preserve the qualification and missing result count. The grid showed two missing check results for seikika-derive. |

After these repairs 32 targeted Storybook views passed. Twelve browser checks
covered three catalog states at both widths and in both themes with no serious
axe findings or overflow. The full story run above predates these repairs.
No third panel scored them. Keep the original verdicts until a new blind replay.

Next, give an operator two similar runs and a lost acknowledgement. Can they
identify the right one and avoid a duplicate? For the reporting path, test whether
a lead can return from a shared link, switch views and name the same outstanding
items with the same caveats. Include a case where two different sets have equal size.
