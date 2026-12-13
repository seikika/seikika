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
