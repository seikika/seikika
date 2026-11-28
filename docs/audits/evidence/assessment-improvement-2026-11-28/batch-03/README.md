# Meets campaign batch 03

Maintainer SDLC. The [frozen cohort](cohort.txt) covers how Seikika evaluates benchmark registrations, rules and scorecards. The starting campaign had 113 of 375 passing. All 20 cohort members were pending an independent review.

## Assessment and repair

- The benchmark scorecard now rejects whitespace-only declarations, result text and pre-registration paths. It requires a commit-shaped pin for each declared repository. The check covers pin syntax. Repository provenance and reproducibility still require evidence from the actual benchmark.
- Protocol-2 registration now detects whitespace placeholders in run definition and reviewer fields. Separate calculated fields keep both checks inside the CEL complexity limit and preserve the order of prior evidence.
- The placeholder fixture covers the distinction between a named benchmark and a registered, completed run. The self-portal suite passed 171 tests.

## Retrospective

The first verification attempt found missing citations in two complete verdicts and rejected a 65-node CEL expression against the 60-node ceiling. A custom review writer also emitted a digit-only subject hash as an unquoted YAML value, which parsed as a number. Fix the citations and split the CEL expression by evidence responsibility. For generated reviews, parse and fill the quoted assessment template that the brief already emits.

The starting queue contained 154,104 bytes. All 20 briefs repeated the same rubric verbatim. Moving the shared rubric above the queue reduced a local projection to 119,794 bytes, a savings of 34,310 bytes (22.3%). This is a payload measurement. Token usage requires provider telemetry. The next framework change should make shared rubrics available in JSON and check that every complete brief can be reconstructed.

The first clean ratchet measured 123 of 375 passing, ten cohort passes, with all 113 previous passes retained. Among the ten pending items, one current review passed every criterion and cited its subject. Its complete criterion lacked a resolving citation, so the queue sent it to another independent review. The current finding already named the actual gap. Route a grounded, current independent review with only missing citations to evidence collection. Keep reviewer conflicts and stale reviews on their existing paths.

## Framework change and replay

The JSON queue now supports shared rubrics. The 10-item replay fell from 84,485 to 68,197 bytes (19.3%). After restoring the shared rubric, the briefs matched exactly. The only work-list changes were the action and reason for the uncited pin review and the corresponding counts. The run manifest records the presentation flag, selected subjects and the matching output digest. A two-rubric fixture verifies reconstruction across multiple rubrics. The routing test also covers stale reviews and assignment conflicts.

The first framework verification caught an added complexity violation in the CLI reporting function. Moving brief assembly into its own function brought that change back within the ratchet. The retrospective records both gate failures because a higher campaign score alone would have missed them.

Adding the resolving citation closed that item. The final campaign measured **124 of 375 passing**, with **11 of 20** cohort passes and all 113 previous passes retained. The remaining nine items are three repairs and six requests for evidence. The [cohort outcomes](outcomes.csv) match the ratchet and manifest replay. Both live runs skipped the runner and GitHub Actions connectors.
