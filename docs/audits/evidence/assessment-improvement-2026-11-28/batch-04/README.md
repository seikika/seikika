# Meets campaign batch 04

Maintainer SDLC. The [frozen cohort](cohort.txt) covers CI reliability, CI security and plugin standards. Its first run selected 20 independent reviews from commit `e3ef2cb5`. Shared-rubric output contained 133,206 bytes and took 19.4 seconds. Filling the quoted templates kept hash fields typed as strings in the resulting YAML.

## Assessment and repair

- Workflow records now account for workflow-level write permissions inherited by jobs. A job can still replace those permissions with a narrower declaration.
- Docker action pins now require a full hexadecimal SHA-256 digest. This verifies pin syntax.
- Plugin path evidence now includes parent-directory segments in a declared working directory. Manifest guidance names the actual name grammar and points users to full schema validation.
- Reviews that described the old URL-only plugin checks or lacked enough evidence for historical linter claims stayed failing or unsure. The scoped test results verify the local behavior. The run skipped the runner and GitHub Actions connectors.

The 101 workspace-connector tests and 171 portal tests passed. The ratchet found no regressions. Meets rose from **124 of 375 to 136 of 375**, with **12 of 20** cohort passes and all 124 previous passes retained.

## Retrospective

The compact queue supplied enough evidence to prepare reviews. The final queue listed pending work, while the overall count and the cohort count still came from pulling a 1,931,285-byte report and joining its campaign entity results with the cohort file. Any presentation limit or action filter also makes a visible row count an unsuitable denominator. Add scope and overall campaign progress from the queue's existing derivation. Verify it against the report and show that action and presentation filters leave it intact. Preserve the report as the verification gate for regressions across all scorecards.

## Framework change and replay

The updated queue showed **12 of 20 selected** and **136 of 375 overall**, exactly matching the [cohort outcomes](outcomes.csv) and the full ratchet report. Removing the added progress field yielded the earlier eight-item queue exactly. A second replay applied `--action repair --limit 1` and returned one work item and the same totals in 4,577 bytes. Both replay manifests matched the output digests. The 10 CLI assessment integration tests, 48 CLI unit tests and 11 GitHub Actions package tests passed, and Clippy and the final ratchet stayed clean.
