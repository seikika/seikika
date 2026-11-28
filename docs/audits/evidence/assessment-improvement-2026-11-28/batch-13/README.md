# Meets campaign batch 13

The [20 subjects](cohort.txt) cover maintainer standards and two rules in the starter portal. The cohort started at zero passing with 246 of 375 passing overall.

## Assessment and repair

The operator-plugin connector now requires a bare stdio executable or a path beginning with `./`. The corresponding standard and design describe where to put arguments and placeholders. The repo-starter guidance now states the all-personal CODEOWNERS policy from D01M7Y57FVX0XYNGMX0A0XJ4GK9. The connector test suite passed 105 cases and the starter portal suite passed eight assertions. On the first live run, 15 of 20 met the standard and the campaign reached 261 of 375. Four independent reviews identified repairs, and one more needed a resolving citation on its actionable verdict.

## Retrospective

The first Meets gate exited 1 with a queue filtered to zero rows. The stdout JSON still had only the advisory queue and progress fields. The manifest recorded the option and exit code, but a reader who receives the result without the process status has to infer whether the gate even ran. Exit code 1 also covers invalid files and stale assessments. Report the gate result and the selected-scope reasons in the output and preserve them in the manifest. Keep the ungated queue shape stable. The independent reviewer can add the source to the citation-only verdict without altering its judgment.

## Framework change and replay

The gate result now travels with the campaign progress in JSON and in the run manifest. The filtered replay showed zero queue rows and reported four subjects below Meets, zero unmatched subjects, and a failed gate. The ungated replay retained the four original repair rows. The exact passing IDs changed by one after the citation was added. The live ratchet also caught an overlong queue renderer during the framework edit, so campaign progress rendering moved into its own function.

The final cohort reached **16 of 20**, putting the campaign at **262 of 375**. All 246 prior passes held. The [cohort outcomes](outcomes.csv) retain the four repairs. The final ratchet, 173 portal tests, 48 CLI unit tests, 12 CLI integration tests, 105 connector tests, eight starter portal assertions, Clippy, CLI documentation fingerprint and operator skill validation passed. Live verification skipped the runner and GitHub Actions connectors.
