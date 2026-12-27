# Rust CEL mutation replay
See [follow-up adjudication](ADJUDICATION.md) for permanent fixtures and the independent CLI comparison.

## Five new, confirmed gaps in Gold definitions

The parser identified 57 edits outside the original panel. All are
single edits to one check. The table counts the repaired portal first
and adds package results only for root survivors. The original
[mutation benchmark](../RESULTS.md) has a separate denominator.

| Additional edits | Total | Root caught | Package caught among root survivors | Error only | All applicable suites green |
|---|---:|---:|---:|---:|---:|
| Deletions involving empty-string comparisons | 6 | 2 | 0 | 0 | 4 |
| Nested integer boundaries | 51 | 26 | 2 | 2 | 21 |
| Total | 57 | 28 | 2 | 2 | 25 |

One nested edit caused a missing evidence key in the root suite.
Another stayed green there but caused an evaluation error in the
meta-scoring package. We count neither as an explicit detection.
The [supplement](supplement.json) tests 26 package-owned edits, including
edits already caught in the root. A failure on a differently named card
does not earn credit for the target. Package parameters can differ.

### What distinguishes the surviving edits?

The [witness run](witness.json) tested these cases separately in a
disposable copy. All five assertions passed on the unmodified policy.
Each corresponding edit then failed the named assertion.

| Scorecard and rule | Input | Expected | Surviving edit |
|---|---|---|---|
| maintainer-page-intent / alternative-explained | Missing route, reason provided | Fail | Remove route existence |
| maintainer-page-intent / alternative-explained | Real alternative, empty reason | Fail | Remove reason requirement |
| maintainer-task-runner / runner-pinned | CI pinned, no local minimum | Fail | Remove local minimum |
| maintainer-task-runner / runner-pinned | Local version set, no CI pin | Fail | Remove CI pin |
| maintainer-skill / description-says-when | “Use when testing CLI” (20 characters, usage cue) | Pass | Change >= 20 to > 20 |

The Taskfile record already existed. It needed an explicit outcome
assertion. The other cases use synthetic records. These checks
demonstrate changed rule outcomes, not a guaranteed level change.
The remaining 20 green edits have no equivalence verdict. No inference
about production error rates follows from this sample.

### Decision

Keep the historical comparison for regression testing. Trial the new
cases as fixture improvements. Even direct condition coverage misses
nested thresholds. A mandatory percentage would reward manufacturing
records for edits that may be equivalent. Review survivors with a
distinguishing input before assigning an assurance gap.

## Method and scope

The original sample contained 82 Gold definitions. The same SARIF
template is consumed twice, so there are 81 inversion controls.
The [plan](plan.json) includes 166 historical edits, one nested edge per
eligible definition, and the six empty-string edits discovered during
plan comparison. The [repaired portal receipt](after.json) covers all
223. The original sample used a restricted matcher that did not select
empty strings. The nested sample uses lexical order, not a random draw.
The diagnostic fixtures were chosen after observing the new survivors.
Neither the rules nor the portal fixtures changed during this study.

## Historical comparison

The Rust generator independently reproduced all 166 original source
edits. The original, repaired and package replays matched all saved
failure indices and messages, including missing-key errors. The AST
audit reconstructed the same decisions from literal score references.
The fresh plans for both archives were identical.

| Historical edits | Combined before | Combined after |
|---|---:|---:|
| Inversions | 81/81 | 81/81 |
| Integer boundaries | 28/33 | 33/33 |
| Operand deletions | 22/50 | 50/50 |
| Total | 131/164 | 164/164 |

These figures include the same package credit and exclude the same
two [collector invariants](../RESULTS.md#exclusions) as the original.
In isolation the [original portal](before.json) explicitly caught
109 edits, had nine error-only runs and let 48 through. The repaired
portal alone caught 142 edits and let 24 through. The
[package replay](packages.json) adds 22 distinct catches to each.
A perfect historical result says nothing about the 57 new edits.

The repaired root (223 edits) took 468 seconds, original root (166)
354 seconds, historical packages (55) 32 seconds and supplemental
packages (26) 28 seconds. These wall times include clean suite runs
but exclude plan construction. Some runs overlapped on a shared Linux
machine. They do not predict incremental CI cost. The pinned CLI was
Seikika 0.19.0 in debug mode. The generator used cel 0.16.1.
