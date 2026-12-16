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
