# Would CI catch a violation?

Maintainers own three checks on this checkout. Run `mise run check:adoption`
after installing the pinned tools, building the CLI and runner, installing
workspace dependencies and populating the Cargo cache. For a clean commit,
`mise run check:language-coverage /tmp/language-evidence.json` also compares
the native ESLint outcomes for script-lint with Git's file list. Inspect the
[adoption baseline](../adoption/results.json) and the actual tool output.

| Practice | Intended population | Breach to try |
|---|---|---|
| lint | Immediate ES modules in scripts, excluding declarations | Add a module that ESLint ignores |
| types | The same population, starting with the strict project | Drop a checked file or add an invalid assignment |
| clippy | Root Cargo workspace with default features and all targets | Introduce a warning in a test target |

Use lint to catch mistakes such as unused variables. Expand strict checking
as modules become ready. Keep clean Rust crates clean, including their tests.
Review additions and missing members against the tree before accepting an
updated baseline. Nested tools and nondefault feature combinations need a
separate scope decision.

## Review the change

1. Run `target/debug/seikika assess check .seikika/adequacy --queue`. Pick a missing or stale practice first.
   For a fresh failure, repair the implementation. For an uncertain verdict,
   collect evidence. A fresh review can still report a failure.
2. Run `target/debug/seikika assess brief practice:lint --portal .seikika/adequacy`.
   Substitute `practice:types`, `practice:clippy` or `system:adoption` as needed.
   Read the cited files at this revision. Compare the native command, working
   directory, target selection, trigger, conditions and failure handling.
   For the full inventory run `python3 -B packages/task-runner/review.py . --full`.
   Read the [reader limits](../../packages/task-runner/README.md#review-a-shared-task).
3. Write the template under this portal at the reported path. Cite an exact
   quote of at least eight characters with a checkout-relative path.
   Cite each criterion. Preserve the original date of
   continuing findings. For a new failure or uncertainty, add the date under
   the verdict, for example `since: 2026-12-25`. Remove it on a pass. Name
   a concrete repair or the evidence needed. If the only evidence is a workflow,
   leave enforcement unsure. Obtain a run for the revision and a required
   merge rule before claiming a block.
4. Run `target/debug/seikika assess check .seikika/adequacy --require-fresh`
   and inspect `target/debug/seikika assess findings .seikika/adequacy`.
   Compare closures with `--changed-since BASE` on committed changes. A fresh
   pass closes a finding. Never refresh an assessment without rereading it.

The existing CI task checks record validity and reports staleness. The findings
are advisory. No model runs inside CI. On a change to the review question,
increase its criterion revision. Challenge a sample of passes at release review.
Use the system brief to revisit missed routes, policy changes, escaped defects
and evidence from later maintainers. Keep previous verdicts in Git.

## When to reopen

The [portal](seikika.yaml) selects inputs for this checkout. Changes to root
task files, workflows, root agent guides or reader code reopen all three
practices. Adding or removing a module reopens the two script reviews. Ordinary
source edits still run the real checks. Inspect changed checking directives.
Review unwatched imports, changes to external CI policy, new study results and
toolchain changes separately. Add a watch when a new input matters repeatedly.
Record the reason for any exception and when to revisit it.

## Exceptions and review load

In the top-level scripts, fix the lint problem directly. Inline ESLint
configuration has no effect and raises a warning that fails the task.
Remove `@ts-ignore` and `@ts-nocheck`. For an intentional type error in
a negative test, use `@ts-expect-error` with a description and rerun the
strict project. Review the explanation. A linter cannot judge its merit.

Read new failures and changed obligations on the PR. If a change invalidates
a verdict, review it there. Group remaining stale reviews at release preflight.
Run the queue in this portal separately from the root portal. Refresh the
practice records before the system record. Check the current branch rules
each time you judge enforcement. They can change without a commit.

## Check for unnecessary reviews

Run `mise run test:task-runner` after changing the reader or the portal.
The [regression tests](../../packages/task-runner/tests/test_review.py)
use the command in this portal. Compare the whole queue in both directions.
A missed change can leave a false pass in place.

| Change in isolation | Reviews to reopen |
|---|---|
| Enroll a script in strict checking and update its baseline | Types and system |
| Add an ESLint failure in the baseline | Lint and system |
| Lose a crate or its clean result | Clippy and system |
| Add or remove a script module | Lint, types and system |
| Edit the shared suppression policy | Lint, types and system |
| Edit an assessment reason or quote | System |
| Change either root Cargo config | Clippy and system |
| Change the repository discovery study results | System |
| Reword the December 25 repository preflight note | None |
| Refresh only the date, version pins or contributors | None |
| Reformat the baseline or add a declaration file | None |

These expectations apply to the current [adoption rules](../../packages/task-runner/adoption.yaml).
Keep a shared watch on policy changes. When adding a rule, check the
[reader](../../packages/task-runner/review.py) against a gain and a loss
before narrowing the watch. Treat a change to any practice fingerprint as
evidence for the system review. Group stale reviews as described above.

Changing the reader itself reopens all four reviews once. Leave the existing
verdicts in place until release preflight unless a change invalidates one.
To reproduce the [earlier review counts](../../docs/research-log/2026-12-25-revisit-ci-adequacy-after-changes-to-tasks-and-scope.md),
use the reader and watches from `6fd00fa2`. The new command requires a
baseline that the earliest checkouts lack.

## Inspect the starting point

Run [discovery](../../packages/task-runner/README.md#trace-checks-before-enrolling-them)
for declared routes. Use the native commands above to measure adoption
and check assessments on the same checkout. The dated preflight note
records past observations. Recheck hosted enforcement at release time.
