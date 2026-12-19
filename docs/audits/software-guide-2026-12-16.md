# Learning a project, taking action and reviewing standards

*Status: time-boxed review, 2026-12-16. This is a simulated design audit.
It does not measure human adoption or relative productivity.*

## Readers and decisions

The panel evaluated six tasks on the same report editions throughout the comparison.

1. A contributor identifies OpenFGA’s language and units, finds a place to learn about authorization checks and explains the limits of the inventory.
2. A maintainer distinguishes a release dependency from evidence of a failed check and shares the finding.
3. A Checkout operator locates a review request, supplies a reason, identifies the approver and distinguishes preview, pending review and verification.
4. A Seikika reader finds action definitions and explains whether a request is possible in this edition and what to do next.
5. A standard author reviews the citation rule itself, names a missing test and explains the limits of the verdict.
6. A reviewer distinguishes two reports numbered 22 and determines which evidence and exclusions a colleague will receive.

## Starting point

The starting revision was `bf0072e9`. Its 209 stories passed in all four
combinations of width and color scheme before the panel saw 72 captures.
Three independent agents received only the questions, rendered views,
metrics and the same [rubric](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/design-audit/references/rubric.md)
frozen for this exercise. Each rated tasks 1, 2, 3 and 5 successful with
friction, and tasks 4 and 6 partial. A screenshot can establish recognition.
It cannot demonstrate a working link, an approval or a verified run.

## Decisions in priority order

| Risk | Alternative considered | Decision and evidence |
|---|---|---|
| 4 · Edition ambiguity | Use the portal name and snapshot number | Two different reports carry the same label. Bind shared findings to the complete static report data and withhold a mismatched finding. |
| 3 · Definition mistaken for authority | Link every action record to a form | Only the target’s published offers belong on the request route. Explain the owner and verification policy on saved definitions. |
| 3 · Passing work mistaken for good policy | Leave the author review at the bottom of the rule page | The 332 passing documents can hide a missing positive test. Put rule quality next to the work result and link the failing expectation to its remedy. |
| 3 · Missing CI evidence mistaken for poor execution | A percentage with a hover explanation | Name the target level, denominator and items with unrun checks beside the link. |
| 3 · Newcomer has to know the schema | Put a larger search box above all record types | Connect a topic to reading material, locations, item details and direct connections. Count observations and distinct paths separately. |
| 2 · Lost context on phones | Repeat the whole scorecard above the item | Put the selected item and evidence before the generic remedy. Enlarge links and retest the exact view. |

The first search prototype returned 495 paths for “check” because the
Staticcheck record type matched even when a path did not. Searching visible
names, descriptions and paths brought the document and implementation into
the same first page. This is a reading aid. Shared words do not prove a
call relationship.

## Independent walkthroughs

Each triplet records three fresh reviewers in a fixed order for that column.
A score of 2 means a task took effort, 3 means it was achievable with
friction and 4 means it was effortless. Each median is per dimension.

| Dimension | Baseline | Median | First pass | Median | Revision | Median | Replication | Median | Recheck | Median |
|---|---|---:|---|---:|---|---:|---|---:|---|---:|
| U1 Answer first | 3 3 3 | 3 | 3 3 4 | 3 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 |
| U2 Reader's language | 2 2 2 | 2 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 |
| U3 Recognition over recall | 2 2 2 | 2 | 2 3 2 | 2 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 |
| U4 Hierarchy and scent | 2 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 |
| U5 Data integrity | 3 3 2 | 3 | 3 3 3 | 3 | 3 4 3 | 3 | 4 4 3 | 4 | 4 3 3 | 3 |
| U6 Consistency | 2 2 2 | 2 | 2 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 |
| U7 Wayfinding and control | 2 2 3 | 2 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 |
| U8 Honest states | 2 2 2 | 2 | 3 3 4 | 3 | 4 3 3 | 3 | 4 4 4 | 4 | 4 4 4 | 4 |
| U9 Accessibility | 3 3 2 | 3 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 |
| U10 Density and responsiveness | 2 2 2 | 2 | 2 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 |
| J1 first impression | 3 3 3 | 3 | 3 3 3 | 3 | 4 4 3 | 4 | 4 4 3 | 4 | 4 4 4 | 4 |
| J2 feel of use | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 |
| J3 progress and pride | 3 3 3 | 3 | 3 3 4 | 3 | 3 3 3 | 3 | 3 3 3 | 3 | 3 3 3 | 3 |
| J4 Voice | 2 2 2 | 2 | 3 3 3 | 3 | 3 3 2 | 3 | 3 3 3 | 3 | 3 3 3 | 3 |

### Tasks and mechanical checks

The six tasks stayed fixed. Each column below counts full successes among
three readers. The remaining ratings were partial. “Small” counts captured
views containing at least one visible link or control below 24 CSS pixels
in either dimension, restricted to the same original 72 views. This is a
design signal. Spacing and exceptions matter for WCAG conformance.

| Build | Learn | Trace | Request | Authority | Standard | Share | Full successes | Story views passed | Captures | Small |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Baseline `bf0072e9` | 3 | 3 | 3 | 0 | 3 | 0 | 12/18 | 836 | 72 | 46 |
| First pass `41097fd8` | 3 | 2 | 3 | 3 | 3 | 3 | 17/18 | 868 | 148 | 46 |
| Revision `0149326f` | 3 | 3 | 3 | 3 | 3 | 3 | 18/18 | 868 | 160 | 46 |
| Replication `57d3b264` | 3 | 3 | 3 | 3 | 3 | 3 | 18/18 | 868 | 160 | 6 |
| Recheck `70a57bab` | 3 | 3 | 3 | 3 | 3 | 3 | 18/18 | 868 | 168 | 0 |

An earlier attempt failed the story probe on the rule review link in both
mobile themes. We enlarged its target and probed again before sending
that round to the panel.

The first pass lost a full success on the dependency task. Making a
dependency visible also made the gap to its evidence more obvious.
The revision restored the route. In that round all readers could explain
the standard's result, yet two caught a false explanation of its test.
Task completion alone would have missed the problem.

We targeted recognition, wayfinding, honest states and responsive density
(U3, U7, U8, U10). All four started at 2. The last panel
gave them 3, 3, 4 and 3 respectively. The median for data integrity (U5)
fell from 4 to 3 on recheck. Reviewers still found it hard to reconcile
unit totals across screens. The small share of waived checks is also
difficult to see in the overall bar even though the count is present.

Across the complete final set there were no observed page errors,
horizontal overflow or undersized targets. The initial two heading-order
findings from axe disappeared. Automated checks cannot establish reading
order for every assistive technology. Browser interaction tests also
exercised keyboard navigation, changes to form inputs after preview,
and rejecting a shared finding from a different report.

### What we would improve next

1. Make the difference between “observed once” and “required every run”
   visible with the two concrete examples side by side. The new explanation
   and test fix the error. A reader still needs to interpret two checks.
2. Put a short language and scope summary beside the reading path, especially
   on phones. Keep the project’s own explanation above a generic file list.
3. Repeat the selected item's name and a short data ID after copying.
   Retain the full digest in the link. Prioritize a correct destination
   before adding a richer confirmation.

### Two major findings from the recheck

One reviewer rated both issues major. The other two saw related friction.
They matter even though all three readers could complete the tasks.

- **File counts.** The checkout and Go module each report 596 files.
  Both start at the same root. The language inventory counts 493 Go
  files. Previously a unit search reported zero distinct paths because
  neither root record has a file path. The catalog and guide now explain
  nesting and the difference in scope. The guide labels records without
  individual paths instead of giving a misleading zero.
- **Finding links.** A standard author could share a review page, then
  had to discover the check map to share an exact finding. A failed
  check now offers **Share finding** on the review itself. The drawer
  names the action and uses the same report identity check as the map.

The [follow-up](https://github.com/seikika/seikika/commit/6bed7e76)
adds browser assertions for both paths. The scores above precede those
fixes. This time-boxed review did not establish two consecutive rounds
with stable targeted scores and no major findings.

## What changed during the walkthroughs

| Finding | Decision | How to check it |
|---|---|---|
| All three readers saw the dependency but lacked a direct route to its findings. One reader rated the task partial. | Attach the record’s own checks to search matches, connections and record details. Order by outcome and link an individual result. | Search for `release.yaml`, open **Connections**, expand the checks and open **Pinned to SHA**. The dependency list alone cannot prove pinning. |
| The same reader could see 286 Go files and 493 Go files without a way to reconcile them. | Compute a real intersection of distinct paths inside the same source. Explain the exclusion of the standard definitions from the work list. | All 286 file-size paths also appear among 493 Staticcheck paths in this edition. The guide’s 1,155 work records and 188 model records account for the catalog’s 1,343. |
| A mobile search could end at the unfiltered totals. | Put the first document and first definition on screen. Collapse the folder comparison after search and scale bars to all matching paths. | Search `check` on a phone. The guide returns 117 records and 52 distinct paths. The document appears before paths with incidental name matches. |
| A list of CNCF tool names leaves a newcomer guessing what each one means. | Display a published annotation from a named, matching record and keep the link to its evidence. | Select `go test` and find OpenFGA. Of 247 project language records, 218 supplied nonempty lists. The term occurs in 142 records. A source match cannot establish execution. |
| Repeating every check disclosure made related records hard to scan. | Link single results directly. Keep a disclosure when there are several. | At 390 pixels wide, the same twelve search results fell from 5,599 to 4,836 CSS pixels in height. |
| The reason could be clipped during approval. A definition could claim “Verified” before any run. | Show the exact preview inputs, target and approver together. Describe the policy as **Verification configured**. | Edit the release after preview. Both the old values and the submit control disappear until the next preview. Inspect the verifier’s observation separately. |

These are changes to the shared renderer, the publication adapter, the portal or the test harness. The publisher supplies the two optional reading guides. Seikika’s own checks and the observations supplied by each source still decide what can be claimed. No extra inference service, code scan or change to the evaluation algorithm was required.

## A standard that passed the wrong test

Two reviewers independently found a major defect after the explanation became visible.
The old rationale for `meta-rule/pins-both-outcomes` had the direction backwards.
A test that expects a failure already catches a rule that accepts everything.
It can miss a rule that rejects everything.

We copied the portal to a scratch checkout, changed only the citation condition
to a constant for each run, and compared suites with and without the explicit
positive expectation. The same sourced design document lacks its required
status. Its citation check should still pass.

| Condition for `maintainer-docs/cites-sources` | Original 232 expectations | New 233 expectations |
|---|---|---|
| Published condition | All passed | All passed |
| Always reject | All passed, defect escaped | One failure on the sourced document |
| Always accept | One failure on the unsourced document | One failure on the unsourced document |

The [new example](../../.seikika/tests/standards.test.yaml) makes the historical
10 of 11 become 11 of 11 in a fresh run. The [package rationale](../../packages/meta-scoring/fragments/catalog.yaml)
and [thresholds guide](../design/thresholds.md) now explain the demonstrated failure.
The publication adapter marks the correction on the older example and leaves
the archived scores unchanged. A correct result on these two extremes cannot
establish that a document’s citations are good, or that a review is trustworthy.

## The cost of reading

We also served a local HTML document to a fresh Chromium page, intercepted
any later requests and alternated two searches six times each. Neither
report made another request. The reading paths are supplied by the publisher.
Search uses published names, descriptions and paths. No language model ran.

We ran this three times at 1366 × 900 with reduced motion in Chromium 156
on a shared four-CPU workspace after the story probes stopped. We measured
from form submission to the frame after the result count changed. After
discarding the first two searches in each run we had 30 observations per
report. Initial load is the median of three navigations until the search
field and count appeared, including local automation overhead.

| Report | Terms | Initial load | Median search | Slowest search |
|---|---|---:|---:|---:|
| OpenFGA | `check`, `release.yaml` | 405 ms | 20.5 ms | 57 ms |
| Seikika tree | `rule`, `docs` | 2,951 ms | 34.5 ms | 96 ms |

The full tree costs more to open. Its uncompressed HTML weighed 28.4 MB,
compared with 2.8 MB for OpenFGA. During concurrent browser checks its
initial load took 7.6 seconds. A slow OpenFGA query took 524 ms under that
load. These are diagnostics for the saved files, with no server transfer,
repository scanning, generation or hosted decompression measured. They
give no basis for a speed comparison to another product.

## Reproduction and limits

- Run `pnpm storybook:build` and `pnpm storybook:probe` for the width and theme matrix. Run `node --test npm/report-ui/scripts/*.test.mjs` for grouping, scope, outcome and link checks.
- The [site smoke test](../../npm/report-ui/scripts/public-guides.mjs) starts with the public OpenFGA example. The [portfolio test](../../npm/report-ui/scripts/portfolio.mjs) uses both [dated examples](../../packages/portfolio/README.md). The [served action test](../../npm/report-ui/scripts/action-runs.mjs) checks a real local request, a second identity, durable handoff and verification. The browser playground uses simulated infrastructure.
- Reproduce the internal report from a checkout with `seikika report .seikika --tree --skip runner,github-actions --baseline .seikika/results.json`. Neither the runner nor live workflow history ran for these local reports. The full static ID includes presentation data and property order. It cannot authenticate the publisher or serve as a cross-version comparison of checks.
- In the tree run at `70a57bab`, the two omissions left 138 workflow and 80 runner outcomes unknown. The review inventory also dropped one of 5,165 language edges. The [ConfigMap template](../../examples/infrastructure/stacks/regional-edge/templates/configmap.tpl) has a review record labeled `pan` without a matching language entity. This limits language attribution. The guide cannot fill in a missing relationship.
- The historical root report and the newer tree have different coverage. Only the controlled test comparison above isolates the effect of the added assertion. The editions sharing number 22 deliberately test link safety.
- Reviewers saw desktop and mobile captures in light and dark themes. The initial panel had fewer destinations. Later panels saw more evidence of paths through the product. These are independent simulated walkthroughs with a changing interface and capture set. They are unsuitable for claims about adoption, time saved, or a blind preference between two named products.
