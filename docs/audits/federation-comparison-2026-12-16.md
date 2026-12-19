# What differs between these two publications?

*Status:* Review of the shared report UI using saved snapshots. This work concerns reporting in the maintainer SDLC. It leaves the policies and evaluation algorithm unchanged.

## Inventory before design

At `0e30b02b` we [inventoried the report and hosted portal](../design/page-inventory.md). Across 46 destinations, 22 had mapped examples, 12 had direct examples only and 12 had neither. All five tasks in the comparison family were in that last group. Each had a purpose and a documented alternative. A missing story says little about the usability of a page. We compared the five jobs on the same questions before selecting a design.

| Destination | Entry point in a public directory | Evidence a reader could obtain | Missing connection |
| --- | --- | --- | --- |
| Shared inventory | Guide | Term frequency, example and record | Direct publication link from the example |
| Check index | Checks | Distribution over the population | Retain two publishers |
| Check results | A published check | Group, filter, inspect evidence | Compare two publishers under that definition |
| Publications | Sources | Search by name or revision | Choose and retain the pair |
| Publication | A source in the list | Report identifier, revision and records | Start from this source and choose another |

Source selection and rule evidence came first. Without both, a reader might compare unlike checks or treat an omitted result as a failed test. Moving the inventory term nearer the top also helps a newcomer learn what the check is about.

## Design choice

A project leaderboard would combine different check populations. An all-project matrix would be 712 publications wide on the reference data. The existing check index answers the population question, so we retained it and added a pair selection there and in Sources. The comparison has a distinct reader task in the inventory. It uses the same overview and existing rule and record views.

We compare published result counts by outcome. Matching uses the existing practice groups, which require identical serialized definitions, local scorecard names, standard identity and rule keys. This conservative match may separate equivalent policies. Equal counts do not imply equal coverage or the same underlying records. No result means there is no result for this definition in this publication. No claim is made about adoption or applicability.

## Tasks fixed before review

A newcomer learns what go test does, its frequency and where to verify a mention. A maintainer compares openfga/openfga and kubernetes/kubernetes. A standards author traces the Go test entry point to the evidence on each side. A steward checks the OpenFGA artifact and who observed it. Two controls ask a Seikika author to distinguish definition quality from workflow conformance and an operator to identify the target and approval requirement in a preview. No request is submitted.

The [portfolio replay](../../npm/report-ui/scripts/portfolio.mjs) exercises dated external observations. The [review map](../../npm/report-ui/stories/review-map.json) uses small fictional publishers so the same boundary cases can be checked without network access.

## Independent walkthroughs

Three fresh agents per panel inspected the supplied desktop and phone captures, text and browser measurements against the [design rubric](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/design-audit/references/rubric.md). They did not see the implementation or earlier scores. They judged what could be established from the screens. Browser tests separately exercised actual navigation. These reviews cannot measure unaided human task completion.

| Task | Before | First revision |
| --- | --- | --- |
| A · Explain a term | 3 pass | 3 pass |
| B · Compare two projects | 3 fail | 3 pass |
| C · Trace the Go rule | 3 partial | 3 pass |
| D · Verify the publisher | 3 pass | 3 pass |
| E · Review the scorecard | 3 pass | 3 pass |
| F · Check a request | 3 pass | 3 pass |

Before and First use the same dated input. In the first round, resolving the publisher required a second search and readers saw only the Kubernetes observation. We captured the same questions after the change with the pair selected. For E and F the inputs were unchanged. The last panels used the rebuilt example. It has updated artifact hashes and two clearer check names. Both repositories retained the same results. The second selection screen was added to the walkthrough so readers could check how the pair was assembled.

### Findings in priority order

1. All reviewers initially failed B (severity 4). A keyword match cannot express a pair. Allow readers to pick publications from the directory or start with one publication. Keep both IDs in a shareable URL and reject an unavailable pair.
2. All initially had partial evidence for C (severity 3). Bring both observations, the same applicability condition and next steps together. Use each publisher's own fields. A skipped check asks for scope and evidence before remediation.
3. A reader flagged the positive name of a failed quality check on the Seikika control (severity 3). Label every link with its failed outcome, including wrapped lines.
4. All readers wanted the reasons behind the difference counts (severity 2). Show a compact plain-language breakdown when a check has at most one result per publication. Avoid making a check-level claim about many records. For dense distributions retain per-record counts. Keep the columns aligned on narrow screens.
5. The guide buried the meaning of a term on mobile (severity 2). Give the term and its attributed example priority. Keep the observed population, counting rule and limits close.

The most useful reward was discovering exactly what both projects demonstrated and what remained unknown. A badge would imply a comparable overall grade. We left it out.

### Scores

Each digit is a score from 0 to 4. Within each cell the first ten digits give U1 to U10 and the final four give J1 to J4. The targeted dimensions were U1, U3, U5, U7, U8, U10, J2 and J4. Each row is independent. A high score on D cannot compensate for a failed B.

| Round and task | Reader 1 | Reader 2 | Reader 3 | Median |
| --- | --- | --- | --- | --- |
| Before A | 2332434432 / 3213 | 3332434432 / 3323 | 2332433432 / 3213 | 2332434432 / 3213 |
| Before B | 0312331232 / 3122 | 0312331232 / 3122 | 0312331232 / 3122 | 0312331232 / 3122 |
| Before C | 2322343332 / 2312 | 2322343432 / 2312 | 2322342432 / 2312 | 2322343432 / 2312 |
| Before D | 4444444434 / 3234 | 4444444434 / 3234 | 4444444434 / 3234 | 4444444434 / 3234 |
| Before E | 3333223323 / 2343 | 4333224323 / 2333 | 4333223323 / 2333 | 4333223323 / 2333 |
| Before F | 4343443434 / 2323 | 4343443433 / 2434 | 4343443433 / 3324 | 4343443433 / 2324 |
| First A | 3333434434 / 3312 | 3333434434 / 3213 | 3333434434 / 3213 | 3333434434 / 3213 |
| First B | 3344343433 / 3233 | 3344343433 / 3333 | 3334342433 / 3233 | 3344343433 / 3233 |
| First C | 4343344433 / 3333 | 3343344433 / 3233 | 3343344433 / 3233 | 3343344433 / 3233 |
| First D | 4444444434 / 3234 | 4443444434 / 3234 | 4443444434 / 3234 | 4443444434 / 3234 |
| First E | 3222223322 / 2332 | 3222223322 / 2332 | 3222223322 / 2332 | 3222223322 / 2332 |
| First F | 4343443433 / 2324 | 4343433433 / 2323 | 4343433433 / 2323 | 4343433433 / 2323 |
| Rebuilt A | 4333434434 / 3223 | 4333434434 / 3323 | 4333434434 / 3223 | 4333434434 / 3223 |
| Rebuilt B | 3344343433 / 3333 | 3344343433 / 3333 | 3344343433 / 3333 | 3344343433 / 3333 |
| Rebuilt C | 3343344433 / 3234 | 3343344433 / 3334 | 4343344433 / 3334 | 3343344433 / 3334 |
| Rebuilt D | 4444444434 / 3234 | 4443444434 / 3234 | 4443444434 / 3234 | 4443444434 / 3234 |
| Rebuilt E | 3323223322 / 2332 | 3222223322 / 2332 | 3323223322 / 2242 | 3323223322 / 2332 |
| Rebuilt F | 4343433433 / 2323 | 4343433433 / 2323 | 4343433433 / 2323 | 4343433433 / 2323 |

All three readers answered all six tasks in the rebuilt round. Originally all three failed to compare the publishers and gave partial answers on the evidence task. The sum of the median scores for comparison rose from 20 to 34 out of 40 for usability and from 8 to 12 out of 16 for delight. These are assessments of selected screens. Readers did not independently navigate the live site.

The panel still wanted to see the name of the one-sided check sooner and to find the skipped result faster on phones. On the mobile quality control, all three flagged the proximity of gold ratings for the work and four failures for the definition. The action preview control also lost a point on the final delight dimension across panels despite an unchanged design. These ratings do not establish convergence or an improvement across the whole product.

## Measurements and limits

The screenshots used Chromium at 1280 × 800 and 390 × 844, light and dark, with reduced motion. No horizontal overflow, script errors or automated accessibility violations were observed in 28 starting states, 28 first revision states or 32 rebuilt states. Phone page heights below include the surrounding navigation. A shorter page alone cannot show usability. B2 changed from the full directory to the selected pair. The additional B1b screen covers selection of the second publication.

| Screen | Before, px | First, px | Rebuilt, px |
| --- | ---: | ---: | ---: |
| A · Shared term | 1484 | 1220 | 1220 |
| B1 · Sources | 844 | 844 | 844 |
| B1b · Second selection | — | — | 844 |
| B2 · Results | 3103 | 2110 | 2244 |
| C · Evidence | 1719 | 1453 | 1429 |
| D · Source | 1037 | 1086 | 1086 |
| E · Definition quality | 5484 | 5484 | 5484 |
| F · Action preview | 2046 | 2046 | 2046 |

The early cached publication lacked the reviewed youki Rust reference. It also counted 137 of 247 language records mentioning go test. Rebuilding both examples from the checked-in inputs restored the reference and changed the count to 142 of 247. Six mentions appeared and one disappeared. Comparing these as a time series would be misleading. Both represent the same study date.

### Reproduce the checks

1. [Build both portfolio examples](../../packages/portfolio/README.md) with a CLI embedding the current reader. Run the portfolio browser test at 320, 390 and 1366 pixels. It verifies source selection, evidence, direct links on reload and return. Run the [publication comparison tests](../../npm/report-ui/scripts/publication-comparison.test.mjs) for multiple records, policy drift, omitted publications, nested identifiers, duplicate display names and both URL modes.
2. Choose Sources in the CNCF report. Search for openfga/openfga, select Compare, search for kubernetes/kubernetes and compare. There are eight matching checks. Five passed on both sides. OpenFGA passed three where Kubernetes had no evaluation. The Go race check is reported only for OpenFGA. A skipped test entry point cannot establish that Kubernetes lacks tests.
3. To independently verify counts, compare consecutive publishers in input order, including the final publisher with the first. For each source, read the raw scorecard name, definition and rule key. Tally each record's explicit rule verdict, count skipped scorecards separately and retain missing verdicts as unknown. Check the union of the two maps against the comparison rows. In this sample all 4,143 rows matched across 712 CNCF and eight Apache pairs. These were 2,771 shared and 1,372 one-sided rows. This covers every publisher once on each side, leaving other pairings untested.
4. In the saved Seikika organization report, compare seikika/astryx with seikika/impeccable. Both the 320 and 1280 pixel runs opened a rule from five rows and returned to the selected pair. This tests the shared reader in the full portal layout as well as the public directory.

The [page inventory](../design/page-inventory.md) now counts 47 destinations and 163 direct examples, including 61 in mapped journeys. All six federation tasks are mapped. The independent walkthroughs provide evidence of comprehension from selected states. They do not certify accessibility with assistive technologies, expert adoption, or human task completion.
