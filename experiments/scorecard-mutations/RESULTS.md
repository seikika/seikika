# Scorecard mutation results

## What Gold missed

All 82 definition scores were Gold at e13104f4. The root portal detected
68 of 81 predicate inversions. A single SARIF source edit broke explicit
assertions for both of its consumers. The remaining 13 were all caught by
their own meta-scoring package tests. The root-only control requirement
therefore failed. Running the root command alone understates existing
detection. Package replay is a supplemental analysis.

For the 52 deletions the root suite caught 21 by false assertion.
The package panel added one (meta-connector/has-fixtures, drop right).
Four more already failed through missing evidence keys alone. Of the
26 that stayed green in both layers, two are equivalent in the measured
collector domain. A survivor only becomes a confirmed escape once we
exhibit a new passing assertion that the mutation breaks.

## Exclusions

* Removing hasMcp from maintainer-plugin/mcp-declared cannot change a
  result emitted by the plugin collector. In
  [plugins.rs](../../crates/seikika-maintainer-facts/src/plugins.rs)
  the collector sets mcpSchemaOk to has_mcp AND the schema check.
* Removing the positive count from meta-connector/has-fixtures cannot
  change a valid connector described by this CLI. The
  [schema](../../crates/seikika-model/schema/manifest.schema.json)
  requires at least one record kind. In
  [model.rs](../../crates/seikika-cli/src/model.rs), no missing kinds
  implies a positive local count for each kind or positive shipped
  evidence. The emitted count takes the greater of the two.

This argument concerns the named producers. Hand-authored contradictory
records or a different producer can break either invariant. Neither
exclusion changes the scorecard or earns a kill.

## What the new fixtures test

The [outcome suite](../../.seikika/tests/outcomes.test.yaml) uses existing
records. It asks for each rule's result explicitly, even if another
failure already stops promotion. For example, the undocumented crate
has no fresh review and therefore no recorded doubts. Deleting the
freshness test would let that absence count as a pass.

The [mixed suite](../../.seikika/tests/mixed.test.yaml) uses a separate
inventory. Every assertion tests a specific rule. Examples include

* A canonical AGENTS.md file need never mention its own filename.
  The connector derives the two booleans separately.
* A connector can have crate docs without a Cargo description or the
  reverse. A generic connector can document its protocol without listing
  a fixed set of record kinds.
* A declared CI command can point at a missing testbed. Selection and
  file existence are different checks.
* A stage can claim to be built while listing an outstanding gap, or
  have no listed gaps without being built.
* A short skill can exceed the token estimate, and 501 short lines can
  fit under the estimate. Two linked files can form a chain, while
  four files can all be linked directly.
* A computed field can be long without nested loops or short with
  two nested loops. A missing charter can have no assignment gaps.
* A read-only job on a risky trigger and a write job on a push are both
  allowed by the trigger rule. Deleting either exception rejects one.

The receipts retain the exact original and edited expressions. Run
`python3 -B experiments/scorecard-mutations/summary.py` to map each
rescued mutation to a named assertion. These are concrete connector
records evaluated by the real portal. They do not establish prevalence
in live repositories or prove which fixtures a real connector emits.

## Replay and decision

| Edit | Root before | Root after | Additional package hits | Combined before | Combined after |
|---|---:|---:|---:|---:|---:|
| Invert a predicate | 68 | 68 | 13 | 81/81 | 81/81 |
| Shift a numeric boundary | 20 | 25 | 8 | 28/33 | 33/33 |
| Drop a condition | 21 | 49 | 1 | 22/50 | 50/50 |

Root-only counts include 109 explicit kills, 48 green runs and nine
error-only runs before, then 142 explicit kills and 24 green runs
after. All 357 original assertions remained in order. The CLI groups
tests by fixture set, so the replay identifies the 33 additions by
suite file and checks the retained sequence. All 390 passed before
and after injecting faults into isolated copies.

Across both layers, 24 previously green deletions on 13 cards now fail
a new assertion. The other nine gains (five boundary edits and four
deletions) replace error-only detection with explicit failures. Eleven
original root kills also had secondary errors. The original fixtures
caught every numeric edit somewhere, counting error-only results.
The two equivalent edits remain green and outside the denominator.

The root-only decision fails its control requirement. With package
credit the evidence clears the three-card threshold. Trial an advisory
check for mixed inputs on simple compound rules in meta-scoring. Show
a missing case and allow review of coupled fields. An unconditional
requirement would demand impossible records for the two equivalent
edits. Keep full mutation replay out of mandatory CI for now.

The baseline run took 337.49 seconds, the expanded run 420.00 seconds
and the 55 package edits 86.07 seconds. These are individual wall times
on shared hardware with other validation jobs running. They do not
estimate incremental CI cost. The new fixtures target these exact
survivors. Detection on novel edits remains unmeasured.
