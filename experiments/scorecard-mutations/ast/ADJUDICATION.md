# Which surviving edits reveal a fixture gap?

The [frozen run](RESULTS.md) left 25 edits green. Five already had
scratch witnesses. For the other 20, the decision rule was to find an
input consistent with the collector and assert its intended rule outcome
before editing the policy. An edit is equivalent here only if the
collector or a manifest invariant prevents the distinguishing input.
Reopen these decisions when those contracts change.

## Seventeen missing boundary cases

Each row identifies one nested integer edit from [the plan](plan.json).
The [new suite](../../../.seikika/tests/mutations.test.yaml) has a separate
inventory. All outcomes below refer to the original checks.

| Scorecard / rule | Boundary path | Why the case matters |
|---|---|---|
| health-campaign / closed-on-time | root.1.1 | An undeclared end status still passes on day 14 of the grace period. |
| maintainer-ci-reliability / fail-rate-under-10 | root.0 | Ten decided runs qualify. One first-attempt failure gives exactly 10%. |
| maintainer-dependency / from-a-registry | root.0 | A dependency absent from the lock gets empty versions and sources in `seikika-facts/src/deps.rs`. An empty list satisfies `all`, so require failure. |
| maintainer-js-coverage / reported | root.0.1 | A node:test report with zero covered lines is a report. |
| maintainer-product-security / checks-in-ci | root.0.0.0 | A bound workflow command with no declared tests fails. |
| maintainer-py-coverage / reported | root.0.1 | coverage can report 0% on a nonempty file. |
| maintainer-review-rules / readable | root.1 | A present rule file at 524288 bytes meets the inclusive cap. |
| maintainer-rust-coverage / reported | root.0.1 | llvm-cov can report 0% on an unexercised crate. |
| maintainer-site / titled | root.0 | API is three characters and contains letters. |
| maintainer-storybook-review / evidence-resolves | root.1.0 | A guide, map and checker can resolve with no stories declared. This fails. |
| meta-campaign / bounded | root.1.0 | Equal start and end dates give zero elapsed days, a valid window. |
| meta-field / computed-readable | root.0 | A computed expression with 60 nodes and one loop meets both limits. |
| meta-rule / both-outcomes-on-fixtures | root.0 | Two failures and zero passes still lack a passing example. |
| meta-waiver / bounded | root.2.0 | Decision and expiry on the same date give a bounded zero-day span. |
| operator-cli / has-help | root.0.1 | “Check YAML” reaches ten characters. |
| release-security / executable-evidence | root.0.0.0 | The same empty test list must independently fail the release rule. |
| user-mcp / described | root.0 | “Search known records” reaches twenty characters. |

The coverage collectors calculate a percentage independently of tool
identity. Reporting zero does not establish adequate coverage. The
declared-record reader and `Contracts::not_in_ci` can resolve paths and
command bindings even when there are no test paths to check.

## Three equivalent boundary edits

All three change `> 0` to `>= 0` at `root.0`. Keep them in the CLI output.

* **maintainer-action-deps / pinned-everywhere**. In
  [workflows.rs](../../../crates/seikika-facts/src/legacy/workflows.rs)
  every use that creates an action entry inserts a pin classification,
  including an empty string for a missing classification. An unpinned
  action therefore has a nonempty set that fails the SHA predicate.
* **meta-connector / has-fixtures**. The manifest requires a record kind.
  [model.rs](../../../crates/seikika-cli/src/model.rs) lists every
  missing kind when shipped and local counts are zero. An empty
  `withoutFixtures` requires positive evidence. The suite checks both
  a complete connector and a feed with zero records.
* **user-cli / exercised**. [user-contracts.py](../../../scripts/user-contracts.py)
  counts actual calls and requires the exact expected keys before emitting.
  Every emitted count is positive. A missing trace leaves no record
  with a matching tool and a zero count.

## Independent verification

The five earlier [witnesses](witness.json) are now permanent. Two further
edits previously caused evaluation errors. Assert that absent frozen
installs fail `maintainer-package/ci-installs-from-the-lockfile` and an
explicit zero rule count fails `meta-scorecard/every-level-has-rules`.
The model publishes a count for every level, including zero.

From the repository root with the rebuilt CLI on PATH, run

```sh
seikika test .seikika --mutations --format json
cargo run --locked --manifest-path experiments/scorecard-mutations/ast/Cargo.toml -- adjudicate
```

The second command reconstructs the frozen baseline with the three added
suites and compares the CLI against 27 isolated full runs with one YAML
edit each. [Receipts](adjudication.json) retain zero-based failure indices
and the CLI witness. A false assertion that names the target counts.
Errors alone never count. These synthetic cases demonstrate sensitivity
to the edits, without estimating their prevalence in production.

Both methods caught 24 of these 27 edits. The three equivalent edits
survived. Across the 57 extra edits the combined total is now 54
detections, including the two prior package detections. This count
does not extrapolate to every rule. The wider portal-only CLI scan at
the time of this review passed 416 assertions and reported 667 killed, 201 survived,
15 errors and 63 untested out of 946 edits. It includes other rules and
paths and counts each consuming card separately. The remaining edits
outside this sample have no equivalence judgment here.
