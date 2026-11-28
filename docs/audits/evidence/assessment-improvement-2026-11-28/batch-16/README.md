# Meets campaign batch 16

The [20 subjects](cohort.txt) cover 11 evidence requests and nine repairs to original assessments of connector, crate, npm and plugin standards. The cohort started at zero passing and the campaign at 279 of 375.

## Assessment and repair

The workspace connector now looks for parsed Rust calls when checking for snapshot closure and missing-ID reporting. Its focused tests distinguish a call from a string, comment or declaration. The local 80-line gold threshold is documented alongside the 150-line silver rule. The first check reached 282 of 375. Three independent reviews gained reproducible evidence from the archived product comparison and a pinned Actionlint run. [Reproductions](reproductions.md)

## Retrospective

The opening cohort and primary queue used separate live snapshots. Their recorded elapsed times were 24.454 and 24.346 seconds while running concurrently. The primary work queue returned only eight of the nine originals because the ninth already passed its own rubric while its review still needed repair. That original needed a third collection with the direct brief command. A review repair should be able to request the current original brief, including a moved assessment path, from the same collected snapshot. Independent reviewer routing and the default queue should remain unchanged.

## Framework change and replay

The new `--with-primary-briefs` option returned the original in a 19.871-second live collection. Its subject and rubric hashes, rubric, path and template matched the direct brief. The integration fixture also verified that a passing original stored at a moved path retains that path and shares its rubric. The cohort replay preserved its passing IDs while the ninth original moved to an independent handoff after repair.

The cohort finished at **3 of 20**, with **282 of 375** passing and all 279 prior passes retained. The [cohort outcomes](outcomes.csv) retain nine handoffs, seven evidence requests and one repair. The connector and CLI tests, the ratchet, 173 self-portal assertions, Clippy, the site CLI fingerprint and all operator skill checks passed. Live verification skipped the runner and GitHub Actions connectors.
