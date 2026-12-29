# Testing functional correctness

*Status:* Guide and initial correctness scorecards implemented in the maintainer portal.

For the maintainer SDLC, start with the behavior that could break and the
consequence for a caller. Record the expected result and choose a test that
would fail if the result were wrong. Run the smallest test that crosses the
boundary where the bug could occur. Keep a few end-to-end acceptance tests
for workflows whose outcome depends on the whole system. Seikika carries the
test evidence and review in its portal. Cargo, the reference implementation
and the acceptance scripts execute the tests directly.

## Choose the test by failure mode

| Failure mode | Test and oracle | Seikika example |
| --- | --- | --- |
| Wrong branch, boundary value or error | Use a focused table of representative inputs, including empty, boundary and invalid values. Assert the result or typed error and any relevant state change. | CEL rules and scorecard levels in [portal fixtures](../../.seikika/tests/standards.test.yaml). |
| State changes under replay, reorder or retries | State the invariant and exercise multiple histories. Use deterministic inputs or record failing seeds and preserve minimized cases as regressions. | Compare outputs across record arrival orders in [reference.rs](../../crates/seikika-derive/tests/reference.rs). |
| Implementations or formats drift | Compare against a separately maintained oracle or a reviewed fixture. Check the complete set of expected outputs and review any update to golden files. | Compare Rust outputs with the [reference model](../../examples/reference-portal/README.md). |
| Callers see the wrong result | Exercise public CLI, API or MCP entry points and assert observable responses, error semantics and postconditions. Where a real boundary matters, use a real compatible service or run shared contract tests against the real service and its fake. | CLI exit status and evidence in [ratchet.rs](../../crates/seikika-cli/tests/ratchet.rs). |
| End-to-end wiring or recovery fails | Use a narrow acceptance journey with isolated state and explicit prerequisites. Include a failure or cancellation case when a partial write would matter. For browser flows, use user-facing locators and condition-based assertions. | Local and federated action journeys in [M5 acceptance](../../scripts/m5-acceptance.sh). |
| An interactive docs page breaks in the reader's browser | Load the built page in a browser and do the reader's task with user-facing locators. Where the build computed the same result natively, compare with it. Check keyboard use, a phone width and axe-core. | [docs-simulators.mjs](../../npm/report-ui/scripts/docs-simulators.mjs), required for every hydrated island ([D01M93JVAV12TTB7CKM6G1D0P96](../decisions/D01M93JVAV12TTB7CKM6G1D0P96.md)). |

A regression test should fail on the buggy behavior and pass with the fix.
Use a negative control when feasible. For example, change the expected
boundary outcome or reverse the comparison in a scratch copy and confirm
the intended assertion fails. An oracle should establish what the caller
observes, including protected state after a rejection. A test that only
checks a process exit code may miss a wrong output or partial write.

## Run and interpret evidence

- Keep normal presubmit coverage fast and isolated. Control the filesystem,
  clock and data as needed. Put Postgres, OpenFGA and browser checks in visible
  CI jobs with the dependencies provisioned and explicit failures when required
  services are missing. Preserve logs, failing inputs and first-attempt results.
- Treat skips, missing reports, empty runs and retries that pass as distinct
  evidence. Record and investigate repeated flakes. CI discovery in a
  workflow shows wiring only. Check the run itself for execution and outcomes.
- Use line and branch coverage to find unexercised code. Inspect gaps on
  changed and high-consequence paths before introducing thresholds. Work from
  a stated denominator and a report for the same revision.
- Use targeted mutation testing to check whether assertions detect plausible
  errors such as inverted comparisons or dropped side effects. Review
  surviving, equivalent and unexecuted mutations separately. Start on
  high-consequence changes where a maintainer can act on the result. Follow
  the [mutation testing standard](mutation-testing.md) for scope and evidence.
- Keep assertions close to the named behavior. When correcting a regression,
  prefer the narrowest test that reproduces it and add a broader case when
  the boundary itself was part of the bug.

## Seikika scorecards

Crates remain the execution unit for Cargo, with structural and runner
evidence on `maintainer-crate`. CLI and MCP remain the interface inventory.
`TestingContract` covers behavior that can span multiple crates, tools and
interfaces. The [initial contracts](../../.seikika/testing/contracts.yaml)
cover derivation and plan, the scorecard gate, and action postconditions.
Add contracts by consequence and identify the workflow files that exercise them.

Each entry in [the catalog](../../.seikika/testing/contracts.yaml) binds
`ciCommands` to job IDs in its `ci` workflow. List the command prefixes that
must remain in those jobs, including the receipt task for a Rust contract.
`maintainer-testing` checks for those run lines and matches the declared tests
against invocations in those jobs. It follows literal mise tasks, conventional
Cargo modules and selected package scripts. A disabled step or another
workflow cannot supply a missing invocation. Shell indirection, feature flags,
conditional jobs and generated cases still require run evidence.

### Read an execution receipt

In the CI run for the candidate commit, download `rust-contracts-<attempt>`.
Compare the workflow, job, run ID, attempt and SHA in `execution.json` with
the Actions run. The workspace job requires OpenFGA and Landlock. Its
[verifier](../../crates/seikika-maintainer-facts/examples/execution.rs)
matches each Rust test file to Cargo binaries, then each declared test
function to a successful libtest result. Missing, ignored, duplicate and
failed cases block the receipt. A workspace result for a mutation contract
is supplemental. Inspect the mutation workflow for the actual mutation run.

For a local replay, set `RUNNER_TEMP` to a fresh temporary directory and
`SEIKIKA_TEST_RECEIPTS` to a new directory `receipts` in it. Name
[scripts/test-receipt.sh](../../scripts/test-receipt.sh) as Cargo's runner for your
platform, as `ci.yml` does, and run `mise run test:rust`. Run `mise run
test:rust:receipts` only after the suite exits successfully.
Keep the checkout, toolchain and build flags unchanged between commands.
A local receipt lacks the Actions identity and service guarantees.
The receipt covers Rust cases in the catalog, including the service probes
when running on Actions. For M2, M3, M5 and the CLI smoke suite, inspect the
completion summaries on that run. A skipped job supplies no result. Other
suites still require their own logs. Discovery alone cannot authorize a release.

### Judge the test design

Use `review-testing` to judge the highest-risk outcomes, whether the oracle
is independent and whether test conditions preserve the failure mode.
A mutation can establish that a particular assertion failed. The reviewer
explains why that defect matters. The subject includes the contract,
specification, implementation, tests and fixtures. For a specification
with a Markdown anchor, the named heading and its subsections determine
freshness. Use a unique heading with a simple slug. Changing a sibling
section leaves the review current. Link every source the judgment depends on.
Changes to shared workflow files are handled through job selection and
run evidence (D01M8T5JVWYE01JCDHEEK56YB71).

Use `seikika assess brief testing-contract:<id> --portal .seikika` and
`seikika assess check .seikika` for review. Run the cited suite, record
before-and-after evidence, and use the report ratchet after the improvement.

## Sources

- Google describes test size, scope, fidelity, coverage and the engineering
  costs of tests that are slow or unreliable. Its unit-testing chapter argues
  for observable behavior and clear oracles. [Testing Overview](https://abseil.io/resources/swe-book/html/ch11.html) · [Unit Testing](https://abseil.io/resources/swe-book/html/ch12.html)
- Ham Vocke explains why to combine focused integration and contract tests
  with a small set of broad journeys. [The Practical Test Pyramid](https://martinfowler.com/articles/practical-test-pyramid.html)
- Playwright documents test isolation, user-facing locators and web-first
  assertions. [Playwright Best Practices](https://playwright.dev/docs/best-practices)
- Inozemtseva and Holmes measured coverage and effectiveness against mutants in
  Java suites. The comparison controlled for suite size and supports using
  coverage to find untested code while requiring separate evidence of fault
  detection. [ICSE 2014 study](https://cs.uwaterloo.ca/~rtholmes/papers/icse_2014_inozemtseva.pdf)
- Google reports deploying mutation testing by focusing on changed code and
  selecting actionable mutants. [Practical Mutation Testing at Scale](https://research.google/pubs/practical-mutation-testing-at-scale-a-view-from-google/)
- Hypothesis documents how generated examples and recorded failures support
  reproducible property tests. [Replaying Failures](https://hypothesis.readthedocs.io/en/latest/tutorial/replaying-failures.html)
