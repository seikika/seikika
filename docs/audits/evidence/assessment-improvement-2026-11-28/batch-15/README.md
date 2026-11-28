# Meets campaign batch 15

The [20 subjects](cohort.txt) cover six repairs to original assessments of meta-standards and 14 evidence requests for existing independent reviews. The cohort started at zero passing and the campaign at 276 of 375.

## Assessment and repair

The six original assessments now describe the current behavior of fixture counts, refresh declarations, field descriptions, fixture reads, rubric discrimination and guidance. Their review requirements follow the original authors and the newly recorded contributor. Each still has a finding about the limits of its deterministic signal. Three existing independent reviews gained evidence from the site connector, rationale fixtures and the pinned Ruff run. The first report reached 279 of 375. [Reproductions](reproductions.md)

## Retrospective

The opening repair required mapping six review subjects back to the original rule IDs before requesting six current primary briefs. The campaign queue already held that relationship in the assessment record, but only expanded briefs exposed it. A handoff intentionally omits its brief, so a script receiving the same row then has to infer the rule from the review subject identifier or open the original file. Expose the underlying entity on a review queue row and verify it against the original files without opening briefs.

## Framework change and replay

The replay mapped all six handoffs to the exact original rule IDs in the frozen repair list using `assessedEntity`. The queue without briefs used 29,791 bytes and retained all 17 open rows. The expanded replay preserved the exact routes, findings and passing IDs after accounting for the new field.

The cohort finished at **3 of 20**, with **279 of 375** passing and all 276 prior passes retained. The [cohort outcomes](outcomes.csv) retain six handoffs and 11 evidence requests. The ratchet, CLI tests, 173 self-portal assertions, Clippy and operator skill validation passed. Live verification skipped the runner and GitHub Actions connectors.
