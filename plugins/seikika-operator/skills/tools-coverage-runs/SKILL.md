---
name: tools-coverage-runs
description: Compare the team's committed file scope with execution evidence from its chosen linters. Use when investigating missing evaluations, verifying a runner migration or publishing capability coverage.
---

# seikika tools coverage runs

1. Read the team's requirements in `.seikika/capabilities.json`. Check file patterns, exclusions and policy changes against the owner's intent.
2. Obtain trusted check-run bundles with normalized per-file outcomes for the current Git revision. Archive native reports with the bundle. Record the producer and engine versions and their actual file selection.
3. Run `seikika tools coverage runs --evidence ci/bundle.json --format json --fail-on-gap`. Pass another `--evidence` for a second bundle. Exit 1 means missing evaluation or empty scope. Exit 2 identifies an input or provenance error.
4. Use each requirement's `missing` and per-file run IDs to investigate gaps. A findings outcome counts as an evaluation. Check those rules in the engine's report. When replacing a runner, compare the same team's expected paths before and after the switch.

Read the capability-coverage package guide for the portable receipt format, producer examples and the scorecard include.

Prerequisite: select a policy and evidence from the same checkout.

```sh
seikika tools coverage runs --evidence ci/bundle.json --format json --fail-on-gap
```
