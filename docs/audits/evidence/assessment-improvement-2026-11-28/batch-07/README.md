# Meets campaign batch 07

Maintainer SDLC. The [20 subjects](cohort.txt) are the remaining maintainer scorecard assessments. The frozen scope contained 19 independent reviews and one evidence follow-up. It started at 148 of 375 overall and zero passing in the cohort.

## Assessment and repair

Fifteen assessments passed. The remaining reviews include obsolete claims about retry links, Cargo advisory coverage, plugin schema validation and unresolved rollup names, plus an unverified Ruff measurement. The site collector now uses the same Markdown link parser as the example collector. It checks titled and reference-style destinations against the publishing base and skips links in code samples. Fragment validation remains a separate finding.

The 104 workspace-connector tests, 171 self-portal tests and ratchet passed. The campaign reached **163 of 375** with **15 of 20** selected subjects passing. Campaign collection skipped the runner and GitHub Actions connectors.

## Retrospective

The run manifest carries scope, coverage and digests. Comparing outcomes still requires opening the corresponding queue output every time. The post-review queue had 43,883 bytes, and the manifest had 5,358 bytes with no outcome summary. Include campaign progress from the same derived snapshot in the run manifest. Check that the exact passing IDs match the queue and that the output digest still verifies.

## Framework change and replay

The replay produced byte-identical queue JSON and a 6,726-byte manifest whose campaign progress and fifteen passing IDs matched the queue. The SHA-256 digest matched the retained output. All 148 earlier passes held, and the [cohort outcomes](outcomes.csv) identify the four repairs and one remaining evidence request. The CLI tests verify the manifest matches a filtered campaign queue and that manifests for other checks omit the campaign summary. Clippy, the final ratchet and all 44 operator plugin skills passed their checks.
