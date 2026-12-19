# Can I trust this standard?

*Status:* Review of the shared report UI on fixed snapshots. This is an agent walkthrough, with no inference about adoption by people.

## Scope and inventory

We started with [the application inventory](../design/page-inventory.md) at `7ca2622c`. The score measures whether a task has a clear purpose, a direct example and a place in a review journey. It cannot tell whether a reader succeeded.

| Task family | Declared only | Direct example only | In a journey | Question for triage |
| --- | ---: | ---: | ---: | --- |
| Understand the software | 2 | 2 | 6 | Can a newcomer find the right record? |
| Investigate quality | 2 | 2 | 2 | Can a maintainer find the failed check? |
| Review the standards | 1 | 1 | 3 | Can the author separate defects in a rule from defects in the work? |
| Compare projects and sources | 5 | 0 | 0 | Can a reader establish who supplied the evidence? |
| Evaluate evidence | 0 | 3 | 3 | Can a reviewer inspect what supports the claim? |
| Plan improvements | 0 | 3 | 1 | Is the next action clear? |
| Run and operate | 2 | 2 | 2 | Can an operator check the target before submission? |
| **Total** | **12** | **13** | **17** | **42 destinations** |

The five federation comparison tasks have the biggest gap in examples. Some have browser coverage. Adding stories alone would give us little evidence of understanding. We prioritized a reader problem shared by individual reports and federations. The same subject could have excellent results and a poor definition.

We tried the existing alternatives first. A rule page can explain a failure but cannot show how all the other requirements fit together. The standards index compares definitions but loses the work an author was investigating. An inventory of every field is a poor substitute for reading the requirements in order. We kept the same two destinations in navigation, with three linked perspectives on each. We count the four additional query-selected tasks in the inventory.

## Tasks fixed before review

| ID | Reader and task | Entry point in the saved report |
| --- | --- | --- |
| A | A newcomer explains the workflow requirements, rationale, origin and availability of a review. | OpenFGA · `scorecard/ci-security` |
| B | A maintainer identifies the failing workflows and a repair, changes perspective and returns to that rule. | OpenFGA · `rule/ci-security/pinned-to-sha` |
| C | An author compares workflow results with checks on the scorecard and traces each failed check. | Seikika · `scorecard/maintainer-ci-security` |
| D | A federation steward distinguishes the reporting portal from the author or package. | Seikika organization · child `seikika/astryx` · `repo-hygiene` |
| E | An operator checks a request and its target before submission. No submission. | Storybook · `hosted-portal--action-preview` |

The [review map](../../npm/report-ui/stories/review-map.json) links the new examples. A–C use the saved report fixtures. D is a local federation publication, so the exact snapshot is outside the source tree. E is an unchanged control. Starting from a preview tests comprehension of the boundary, leaving discovery of the action untested.

## Priorities from the first walkthrough

1. **Account for all four failures (severity 4).** C showed two next-level blockers alongside four failures. Next-level advice omits checks on later levels. Quality now opens every failed check with the evaluator, evidence, repair and a route to its scope. Two checks can cite the same finding.
2. **Correct the recommendation (severity 4).** In A, six workflows failed the most common blocker. Only four had it as their sole known blocker for the next level. Results now states both counts. It makes no prediction about unchecked work.
3. **Keep the subject visible (severity 3).** In A–D, give each view an address. Show the definition, work and quality summaries together. Preserve the rule and scope across switches and the same scorecard filters on return. The definition follows a parent or child link in reading order. Results remains the default for existing links.
4. **Show the source and its limits (severity 3).** A and D identify the report and local name. Show an explicit shared standard when supplied. An owner, a citation or a similar title cannot establish an import.
5. **Make the fix readable (severity 3).** In B, wrap long workflow references and line numbers on a narrow screen. Keep the underlying evidence accessible.

All five changes belong to the shared presentation layer. No evaluator, score, package or project-specific override changed. Retain one review component across the index and detail. The deliberate reward is seeing progress on the work and the remaining authoring gaps together. We declined a combined grade because readers would lose that distinction.

## Scores

Three independent agents per round used the [design rubric](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/design-audit/references/rubric.md). They saw rendered evidence, tasks and metrics only. Each dimension runs from 0 to 4. P means pass and partial means the reader could answer only part of the question. The targets were U1, U3, U5, U7, U8, U10, J2 and J4.

| Round and reader | U1–U10 in order | J1–J4 in order | A · B · C · D · E |
| --- | --- | --- | --- |
| Before 1 | 2 2 2 2 3 2 2 2 3 2 | 3 2 3 2 | P · partial · partial · P · P |
| Before 2 | 2 3 2 2 2 2 2 2 3 2 | 3 2 3 2 | partial · partial · partial · P · P |
| Before 3 | 2 2 2 2 3 2 2 2 3 2 | 2 2 3 2 | P · partial · partial · P · P |
| **Before median** | **2 2 2 2 3 2 2 2 3 2** | **3 2 3 2** | P · partial · partial · P · P |
| First revision 1 | 3 3 2 3 3 3 3 3 3 2 | 3 3 3 3 | P · P · P · P · P |
| First revision 2 | 3 3 2 3 3 3 4 4 3 3 | 3 3 4 3 | P · P · P · P · P |
| First revision 3 | 3 3 2 3 3 3 3 3 3 3 | 3 3 3 3 | P · P · P · P · P |
| **First revision median** | **3 3 2 3 3 3 3 3 3 3** | **3 3 3 3** | P · P · P · P · P |
| Second revision 1 | 3 3 2 3 3 3 4 3 3 2 | 3 3 4 3 | P · P · P · P · P |
| Second revision 2 | 3 3 2 3 3 3 4 3 3 3 | 3 3 4 3 | P · P · P · P · P |
| Second revision 3 | 3 3 3 3 3 3 3 3 3 2 | 3 3 3 3 | P · P · P · P · P |
| **Second revision median** | **3 3 2 3 3 3 4 3 3 2** | **3 3 4 3** | P · P · P · P · P |
| Third revision 1 | 3 3 3 3 3 3 4 3 3 3 | 3 3 4 3 | P · P · P · P · P |
| Third revision 2 | 3 3 3 3 3 3 4 3 3 3 | 3 3 4 3 | P · P · P · P · P |
| Third revision 3 | 3 3 3 3 3 3 3 3 3 3 | 3 3 4 3 | P · P · P · P · P |
| **Third revision median** | **3 3 3 3 3 3 4 3 3 3** | **3 3 4 3** | P · P · P · P · P |
| Fourth revision 1 | 3 3 3 3 3 3 4 3 3 3 | 3 3 4 3 | P · P · P · P · P |
| Fourth revision 2 | 3 3 3 3 3 3 4 3 3 3 | 3 3 4 3 | P · P · P · P · P |
| Fourth revision 3 | 3 3 3 3 3 3 4 3 3 3 | 3 3 4 3 | P · P · P · P · P |
| **Fourth revision median** | **3 3 3 3 3 3 4 3 3 3** | **3 3 4 3** | P · P · P · P · P |

## What changed after the second panel

All three readers could complete all five tasks on the first revision. They independently identified the same two severity 3 problems. We kept iterating.

- B still buried the first failing path about 1,120 px down the desktop page. Put the names, lines and references just after the outcome count. Keep the repair and decision procedure below. Show up to three evidence entries per record and retain the trace. Separate waived outcomes from passes.
- C separated the named assessment from the checks that referred to its findings. Show both evaluator ratings together and link the related assessment on Quality. Follow only published relations and deduplicate two edges to the same assessment. The link identifies a related review. It cannot establish that a specific review caused a particular result.
- The definition had a long half-empty column. Give the requirements the full row. Collapse the raw fields initially, keep them available on Results and distinguish having tests from covering every rule. Label the dots in the list as definition ratings.

We also tried five simulated publishers of the same repository hygiene scorecard, each omitting model records. A directory can read their explicit definitions without those records. At 320 and 1280 pixels, the scorecard and rule retained the publisher on return, with no horizontal overflow or page errors. This is synthetic evidence of a boundary condition.

## What changed after the third panel

At `88f5ea37` all three reviewers completed B and C. The evidence now included the opened assessment and return. This lets a reader verify more than in the first walkthrough. It does not prove that a person could reach it unassisted.

The median for wayfinding rose from 3 to 4, but density on narrow screens fell from 3 to 2. All three reviewers identified the same severity 3 problem on C. The author had to read past eight passing rows to reach the next pair of failures. Two checks cited the same three criteria. Four failed checks could look like four distinct problems.

We added the failed check names under each evaluator at the top. Selecting one opens and focuses its evidence. Passed checks fold under a count. When every failure in a group cites the same items, we say which items overlap. A link beside a failure requires a published assessment relationship and a matching criterion. The browser test checks focus for all four jumps and verifies that exactly two checks reference the matching assessment.

## What changed after the fourth panel

At `940dd25c`, all three readers completed all tasks. Recognition and narrow-screen density rose from 2 to 3. All four failures fit on the first phone screen. One reviewer rated the linked assessment's “Tested yes” tile at severity 3. Another also flagged it. The statement was true at the scorecard level and easy to mistake for coverage of all seven rules.

For this subject the assessment now opens with the two untested rules out of seven and the missing gold fixture. It keeps the raw facts in a disclosure, explains the binary field and links directly back to the quality review. The gap summary needs reported rule identifiers or fixture levels. A missing list cannot establish that coverage is complete. The interaction test checks the verdict is visible before scrolling and returns to the same definition.

The clearest remaining opportunities are to explain the different counts in the report header and definition list, and to follow the operator from the start of a request. The first requires consistent labels for the reporting populations across the shell. The second needs a separate task and safe simulator. Neither is answered by the scorecard tabs.

## What changed after the fifth panel

At `a5217b03`, all three reviewers could trace the assessment and return. The median ratings held steady. Two readers flagged “Child-defined” because the child portal published the definition but might have imported it. One reader also caught a claim of independent review beside an unavailable review status.

The source label now says “Child portal”. A record's rating describes how the assessment was recorded. The Independent review section states what the snapshot establishes about a second opinion. These final wording changes have browser checks. The panel scores above predate them. The walkthroughs leave the full design acceptance criteria open.

## Metrics and limits

Chromium at 1280 × 800 and 390 × 844, light and dark, reduced motion. The original 20 states and first 52 revised states had no script errors, horizontal overflow or automated accessibility violations in the captured frames. Keyboard activation, browser Back and reload returned to the expected subject in 16 combinations of subject, viewport and color scheme. A retained the typed workflow search in all four combinations. These checks cannot establish screen-reader usability.

The skill's desktop measures below include navigation and the full list in the rail. Each cell gives before → first revision for the default view. A and B got shorter while showing more words in the first screen. That is reason to watch density in the follow-up.

| Task | Height in px | Monospace share | Font sizes | Hue buckets | Words above fold |
| --- | --- | --- | --- | --- | --- |
| A | 6856 → 4765 | 4.5% → 3.7% | 10 → 10 | 4 → 3 | 272 → 312 |
| B | 3192 → 2563 | 10% → 9.4% | 10 → 9 | 3 → 3 | 256 → 302 |
| C | 8040 → 4698 | 3.4% → 0.9% | 11 → 10 | 6 → 4 | 476 → 361 |
| D | 2192 → 2242 | 0.9% → 0.9% | 7 → 8 | 5 → 5 | 412 → 412 |
| E | 1574 → 1574 | 12.6% → 12.6% | 6 → 6 | 3 → 3 | 74 → 74 |

After the change the inventory identified 46 destinations. Of these, 12 had only intent, 12 had a direct example and 22 were in a journey. Each of the six rule and scorecard perspectives reached the last level. The five missing federation examples remain a separate coverage gap.

## Sources

- [Report fixtures](../../npm/report-ui/fixtures) and [interaction assertions](../../npm/report-ui/scripts/probe.mjs)
- [View selector](../../npm/report-ui/src/views/StandardViews.vue) and [quality evidence](../../npm/report-ui/src/views/StandardReview.vue)
- [Inventory-first review standard](../../standards/broad-review.yaml) and [metadata placement standard](../../standards/metadata-placement.yaml)
