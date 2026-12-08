---
date: 2026-12-08
pr: 579
---

# Mutation testing for Rust and JavaScript

Research initiative [#578](https://github.com/seikika/seikika/issues/578).
The [maintainer standard](../design/mutation-testing.md) uses targeted mutation
testing alongside the project's ordinary tests, line coverage and correctness
reviews. Google reports that selecting actionable mutants in changed code
helped make mutation testing practical in code review. The pilot starts with
fixed, small scopes so repeated reports have comparable denominators.

| Framework | Fit for this repository |
| --- | --- |
| cargo-mutants | Pinned Rust works with the released runner, which uses Cargo's existing package suites and can filter by source or diff. It recompiles for each mutant and distinguishes skipped-by-compiler changes from test failures. Selected. |
| Mutagen | Its procedural macro instruments test builds and avoids recompilation per mutant. The documented workflow needs nightly Rust and source annotations. |
| Mull | The project's supported languages are C and C++. Its LLVM integration does not provide the Cargo and Rust setup the pilot needs. |
| StrykerJS | The command runner can run the existing Node tests against JavaScript and instrumented TypeScript. It offers JSON evidence and a later path to a runner with per-test coverage. Selected. |
| Mutode | The documented Node test-command integration fits JavaScript. Its supported syntax and examples do not establish compatibility with the TypeScript surfaces in this pilot. |
| StrykerJS with Vitest | The runner can select covering tests, but adopting it now would add another runner and a test configuration. Revisit if process startup becomes a bottleneck. |

The audit found Rust fixture comparisons and property tests for plan output, and
unit fixtures for source expansion and precedence. The UI kit already exercises
grid summaries, and the report tests classify rendered scorecard standings.
All four scopes can run without a browser, database or external test data.

## Rehearsal

Started at `f9a4d6f365163e96c2c8299acf6a551cac6c16be` on Linux x86-64 with
Rust 1.97.0, Node 24.22.3, pnpm 11.25.0, cargo-mutants 27.1.0 and StrykerJS
10.1.1. The locked Cargo suites for derive, model and expressions passed,
as did the unmodified report and grid Node tests. The Cargo dry run with both
crates' full suites spent 38 seconds running tests after compilation. The
pilot uses existing library and reference targets so each mutation can
exercise the relevant assertions with less CI work.

Stryker initially picked up untracked Cargo build outputs, and a concurrent
build removed a file while the sandbox was copying it. Excluding `target/`
from the sandbox left only repository inputs and let the dry run pass.

### Initial JavaScript results

| Source module | Killed | Survived | Mutation score |
| --- | ---: | ---: | ---: |
| Report standing | 232 | 44 | 84.06% |
| Grid aggregation | 173 | 111 | 60.92% |
| Total | 405 | 155 | 72.32% |

The original tests completed 560 mutations in 9m 26s with no timeouts or
tool errors. Stryker's command runner had coverage analysis off, so its
`NoCoverage` count cannot tell which survivors lacked execution.

The first hosted run with stronger assertions killed 459 of 560 mutants
(81.96%). It caught 257 of 276 mutations in report standing and 202 of 284
in grid aggregation, with zero timeouts or tool errors. A concurrent local
run timed out on seven grid mutations. The targeted retry resolved six as
killed and one as surviving. [Hosted mutation run](https://github.com/seikika/seikika/actions/runs/48186838726)

The second pass used 136 targeted mutants to check new assertions for
outcome labels, shared standings, mixed numeric inputs, and level and boolean
ordering. It caught six additional report mutations and 38 additional grid
mutations that had survived the first pass. The grid's assessment records a
surviving change that bypasses the most-common-values limit in the detail view.

The second hosted run killed 503 of 560 JavaScript mutants (89.82%) in 1m 28s.
Report standing reached 263 of 276 (95.29%) and grid aggregation reached
240 of 284 (84.51%). All seven previous timeout cases completed in this
run. [Hosted mutation run](https://github.com/seikika/seikika/actions/runs/48187649956)

The first hosted Rust job exposed a missing output parent on a clean
checkout. The mise smoke job also showed that its Aqua registry lacked
cargo-mutants. The Rust task now creates its output parent, and mise uses
the pinned GitHub release. CI still verifies the release archive's checksum.

### Rust results

The local run caught all 40 mutants across the selected library and
reference test targets, with no survivors, timeouts or build failures.
`seikika-derive` caught 25 and `seikika-model` caught 15.
The corrected hosted job also caught all 40 in its four-minute run.
[Hosted mutation run](https://github.com/seikika/seikika/actions/runs/48187649956)

## Sources

- [Google's mutation testing study](https://research.google/pubs/practical-mutation-testing-at-scale-a-view-from-google/)
- [cargo-mutants source and CI examples](https://github.com/sourcefrog/cargo-mutants)
- [Mutagen](https://github.com/llogiq/mutagen) and [Mull](https://github.com/mull-project/mull)
- [StrykerJS configuration](https://stryker-mutator.io/docs/stryker-js/configuration/) and [Vitest runner](https://stryker-mutator.io/docs/stryker-js/vitest-runner/)
- [Mutode documentation](https://github.com/TheSoftwareDesignLab/mutode)
