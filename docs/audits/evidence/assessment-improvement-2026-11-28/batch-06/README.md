# Meets campaign batch 06

Maintainer SDLC. The [20 subjects](cohort.txt) cover the maintainer, operator, package author and user lifecycles. The starting queue showed 152 of 375 passing overall, zero in the cohort and all 20 available for independent review.

## Assessment and repair

Six records had independent authorship. Three of those reviews passed. The other three need updated evidence on the design-review commands, the release image and current telemetry artifacts. The documented local authoring, validation and test gates now include 21 measured runs over the reference portal, starter, self-portal and two package fixtures. The user SDLC design also distinguishes repeatable fixture reads from the REST read-your-writes version floor. See the [measurement samples](stage-timings.csv).

The intermediate campaign showed 155 of 375 passing. The runner and GitHub Actions connectors were skipped for campaign verification.

## Retrospective

Fourteen cohort originals named a Cursor assessor in YAML and credited Codex for two added verdicts in a comment. The queue treated the primary assessor name as the entire authorship record. A sweep found 21 such assessments, including seven outside this cohort that were counted as Meets on the strength of Codex reviews. Those seven were accepted because the tool could not see the shared authorship. Leave the fourteen cohort assessments for an independent reviewer. Record the 21 contributions as structured data, detect overlap on either side of a review, and rerun the original selection.

## Framework change and replay

The assessment schema now accepts a `contributors` list, carried into collection and compared with the full authorship of a review. Queue results name the additional contributors when routing an assignment. The original primary names and historical attribution remain in place.

The replay kept all three newly verified passes and routed precisely fourteen cohort subjects to an independent reviewer. The other three pending subjects are two repairs and one evidence request. The overall count is **148 of 375**, reflecting the three new passes and removal of the seven earlier self-reviews. The [cohort outcomes](outcomes.csv) and [authorship corrections](authorship-corrections.csv) identify the exact subjects. The replay returned zero invalid files and its digest matched the manifest. A focused test verifies that either side sharing a contributor disqualifies the review even when its hashes and citations are current. The focused connector and CLI tests, meta-scoring package tests, 171 portal tests, Clippy and the ratchet passed.
