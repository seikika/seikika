# Can a Gold scorecard lose a condition undetected?

## Decision fixed before scoring

At e13104f46f2c00ed4e223058ad7bb45b24be0573, enumerate every Gold
definition under scorecard:seikika/ in the checked meta-scorecard baseline.
Use the real `seikika test .seikika --format json` against isolated copies.
Hold the CLI, portal, assertions, fixtures and runner constant per arm.
Open calibration, maintainer adjudication, no agent or field comparison.

* Invert the first declared check (including judged checks) with both outcomes pinned per
  card as a positive control. Count a shared fragment edit once and report
  both consumers. Require every card to detect the control.
* Move each direct nonnegative integer comparison one step (toggle
  strictness for inequalities, increment the literal for equality).
* Delete each side separately from every two-atom AND or OR over distinct
  direct entity fields. Include booleans, size comparisons, integer bounds
  and simple string equality or inequality. Exclude macros and nesting.
  The distinguishing inputs are mixed truth values, with the retained
  atom true for AND or false for OR. Check reachability separately.

One mutation changes one source check. Credit only failed assertions
on the affected scorecard in a complete, otherwise healthy run. Save
unrelated failures, errors and timeouts separately. Require a nonempty
green baseline before and after. A killed mutant has a concrete original
test witness. Confirm survivors with added distinguishing records and
explicit rule assertions that pass the original and fail the mutant.
Leave unresolved and equivalent edits outside confirmed detection rates,
list them individually and report raw counts. Never infer equivalence
from survival alone.

Recommend mixed-condition checks for further trials if at least three
different Gold cards have witnessed survivors and fixture-only additions
kill them all on replay without breaking the original suite. Otherwise
retain current checks. Measure wall cost. No CI threshold, no inference
about rule removal, changed scope, business validity, or arbitrary CEL.

Pilot amendment before the complete run. An inversion also removed an
evidence key. Count only explicit Boolean false witnesses, requiring a
hit per affected card. Retain secondary evaluation errors separately.
Reject missing-key-only failures. The pilot is discarded.

## Replay

Run from the repository root with the pinned source commit available
locally (including Git history). The measurement used Linux, four CPU
cores available to the container, Python 3.12.14, PyYAML 6.0.3 with
LibYAML, Git, tar, and a debug build of Seikika 0.19.0 from the measured
tree. Follow the root build instructions including the embedded UI.
Expose the CLI and its connectors on PATH. No live connector reports
or service credentials are required.

```sh
export PATH="$PWD/target/debug:$PATH"
d=experiments/scorecard-mutations
python3 -B "$d/grade.py" | diff -u "$d/controls.json" -
python3 -B "$d/run.py" "$d/before.json"
python3 -B "$d/run.py" "$d/after.json" --witnesses
python3 -B "$d/packages.py"
python3 -B "$d/summary.py"
```

The replay rewrites the three observation files. Compare them ignoring
elapsed seconds. A receipt without seconds is incomplete. The root harness
uses three workers with fresh copies per edit and a 90 second subprocess
timeout. Assertions are identified by file and name. The zero-based
failure indices refer to each receipt's assertion roster. A multi-card
assertion is eligible when it directly names the edited card. Its result
alone cannot identify a particular subexpression. For the improvement
test require a newly added targeted assertion as well.

The only inputs added to the pinned portal are the current
`.seikika/fixture-sets/mixed` tree and the two appended suites
`tests/mixed.test.yaml` and `tests/outcomes.test.yaml` under
`.seikika`. The two runs must have the same mutations and retain every
original assertion. Use this experiment's checkout for those additions.

## Supplemental package replay

The root test command does not execute all tests credited by meta-scoring.
After examining how the portal imports those checks we added a separate,
serial replay of every package source edit in its owning test portal.
Keep the original root-only decision visible. Package parameters and
scope may differ. Give supplemental credit only for an explicit false
assertion naming the same card under the same source edit. Package
suites stay unchanged between arms. Their failures are indexed within
the package. This measures repository fixture detection, not detection
by the root test command alone.

See the [mutation testing standard](../../docs/design/mutation-testing.md)
and the [observed results](RESULTS.md).
