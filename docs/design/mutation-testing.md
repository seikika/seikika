# Mutation testing standard

*Status:* Maintainer SDLC standard for the initial Seikika pilot.

Maintainers use mutation testing to check whether existing assertions detect
plausible faults in consequential behavior. The mutation tools run independently.
Seikika carries the scope, evidence and review through its existing
[correctness contracts](correctness-testing.md).

## Scope and obligations

The maintainer group owns the pilot. Start with deterministic logic that
controls published data, decisions or state transitions. For each enrolled
behavior, declare the source paths, ordinary test entry points and CI workflow
in its correctness contract. Review that scope when the behavior or dependencies
change. Keep generated assets and external service journeys outside the pilot
unless a repeatable run can exercise them safely.

1. Run the unmodified suite in an isolated checkout or tool sandbox. A failing
   baseline, empty run or missing report gives no mutation evidence.
2. Run the pinned tools against the declared production code. Record the source
   revision, tool versions, configuration, ordinary test result and counts by
   outcome. Preserve the raw CI reports, including failures.
3. Read survivors and uncovered mutations alongside the public behavior. Add a
   test that distinguishes the expected result from the plausible fault. Keep
   verifiable equivalent cases in the evidence with a reason. Investigate
   timeouts and tool errors before treating a result as reliable. Report
   unviable Rust mutations separately from code changes caught by assertions.
4. Run the unmodified suite again and confirm that the new assertions catch the
   targeted faults. Use `testing-contract-quality` assessments to cite those
   assertions and the run evidence. Assess missing evidence as uncertain.
5. Keep CI findings visible and compare each surface against its own baseline
   with the same scope and tool versions. Use observed CI cost and survivor
   quality before choosing a required gate or expanding the scope. A single
   percentage across toolchains obscures differences in the generated faults
   and the way the tools count their outcomes.

## Reproduce the pilot

Use the repository toolchains from the checkout root and install the workspace
with `pnpm install --frozen-lockfile`. Run `mise run test:mutation:rust` and
`mise run test:mutation:js`. Setup through `mise install` includes cargo-mutants,
and the frozen pnpm install includes StrykerJS. The mutation workflow runs the
suites independently for relevant PRs, on a weekly schedule, and on demand.
Rust output is under `target/mutation/rust/mutants.out`. JavaScript output is
under `target/mutation/js`. [Mutation workflow](../../.github/workflows/mutation.yml)

| Runtime | Production modules | Ordinary tests |
| --- | --- | --- |
| Rust | `seikika-derive/src/plan.rs` and `seikika-model/src/entries.rs` | The library and `reference` test targets for each enrolled package |
| Node | Report standing and shared grid aggregation | `standing.test.mjs` and `grid-aggregate.test.mjs` |

See the [research log](../research-log/2026-12-08-mutation-testing-for-rust-and-javascript.md)
for framework evaluation and baseline results.

## Sources

- [Practical Mutation Testing at Scale](https://research.google/pubs/practical-mutation-testing-at-scale-a-view-from-google/)
- [cargo-mutants CI guidance](https://mutants.rs/ci.html)
- [StrykerJS command runner](https://stryker-mutator.io/docs/stryker-js/configuration/#testrunner-string)
- [Stryker mutation outcomes](https://stryker-mutator.io/docs/mutation-testing-elements/mutant-states-and-metrics/)
