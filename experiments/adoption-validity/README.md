# Does gold predict useful protection?

Maintainers can replay two deterministic trials against Seikika at
`0adfb4b984f02cac8d1535865461d09aea993c13`. Register the tests before
collecting outcomes. Keep scored inputs separate from grader controls.

## Fixture sensitivity

For every rule in every local card, replace the resolved check alone with
`true` and then `false`. Recompute each fixture inventory independently.
A scored mutation needs an observed baseline pass or fail that flips at the
target rule on the same entity. Count only an assertion evaluating to false
as a kill. Report evaluation errors and unwitnessed mutations separately.
Compare the default suite to the union of default, handoff and release on
the same mutants. Report marginal kills. Require 100% detection for these
extreme faults. A single survivor disproves that all these faults are caught.

Also flip the inclusivity of each simple comparison of a field against a
numeric constant. Report sensitivity to those boundary edits separately.
No changed fixture outcome means no witness, not proof of equivalence.
Keep every row. Do not infer the effect of elapsed development time,
the correctness of a threshold or general mutation coverage.

## Repository replay

Use the frozen regular text trees for ky, anyhow, ripgrep and node-rs from
[the existing sample](../gradual-discovery/sample.json). Verify their
[digests](../gradual-discovery/trees.sha256). The first two cover separate
language ecosystems. The last two exercise workspaces. Never execute
upstream code. Install the same 500-line file standard for existing source
extensions, fixture pair and adoption package at all grades. Bronze lacks
the review. Silver records unresolved feedback. Gold records passing
decisions. These are synthetic controls. Keep machine policy identical
to isolate the effect of review state. Require the intended starting grades.

Apply each change alone after setup, then compare to that arm's clean
report. A detection needs a new failed check at the expected subject.
Count a new oversized source file and an oversized file in a new nested
component against the file rule. Count an unassigned programming language
against assigned-files. Probe a new oversized file outside the connector
globs, loss of the failing fixture assertion and a redundant policy copy.
Require a targeted file violation or coverage finding for the blind spot,
a lost testing signal for the assertion and a shared-policy finding for the
copy. An existing failure, unrelated score drop or command error earns
no credit. Use a file exactly at the limit, a small nested file and a
documentation change as negative controls. Count any newly failed rule
on the monitored cards as a false alarm. Retain all cases per repository.

The proposed predictive bar requires at least 90% recall at gold, at least
20 percentage points over bronze and under 5% false alarms. A miss rejects
the bar for this replay. Even a pass cannot establish predictive validity
in the field. The separate maintenance bar of at most 25% extra effort
over silver requires actual longitudinal handoffs. Leave it unscored.
These open probes test automatic feedback after initial review. They
cannot measure reviewer judgment, independent teams or held-out incidents.

## Check the published run

This section was added after scoring. The design above matches the frozen
commit. Follow the [benchmark procedure](../../docs/design/dx-benchmarks.md)
and [authoring checks](../../docs/design/benchmark-authoring.md). From the
checkout root with Python 3.11+ and PyYAML, verify the saved case counts.

```sh
python3 -B experiments/adoption-validity/summary.py
```

Expect 834 mutation rows and 108 repository cases. Read the
[findings and replay commands](RESULTS.md) and the
[independent audit](ADJUDICATION.md) before drawing conclusions.
