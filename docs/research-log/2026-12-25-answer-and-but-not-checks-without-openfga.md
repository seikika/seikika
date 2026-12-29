---
date: 2026-12-25
---

# Answer `and` and `but not` checks without OpenFGA

First reads under a `but not` rule are now about as fast as under the rules answered before. This
records the evidence for [D01MAP66R46NGTG323CG1DYY687](../decisions/D01MAP66R46NGTG323CG1DYY687.md).

## Agreement with OpenFGA 1.22.1

- One run over 6,000 random models with up to 37 tuples each decided 1,575,785 checks. None differed.
  Another 14,215 were left to OpenFGA. `but not` relations were allowed 7,670 times and denied 110,422
  times. OpenFGA got 4,168 checks on them because of a loop. A wildcard was on the subtracted side of
  6,572 decided checks.
- The committed test runs 600 models in memory and 300 through the Postgres view. It fails unless every
  rule type is both allowed and denied more than 100 times, and unless it meets loops, subtracted
  wildcards and, through Postgres, unreadable names under `but not`.
- Two fixed tests pin that an undecided or looping operand of `but not` never becomes an answer, also
  under a second `but not`, and that a subtracted wildcard removes every user of its type.
- The first version stopped at the operand that settled a rule. The Postgres run found a check it
  allowed and OpenFGA denied. A group whose `barred` list named its own members put a loop under a
  `but not`. The index now leaves such a check to OpenFGA, and the runs above are from after that fix.

- Reading the code turned up a second gap that random models had not. A group resolved near the top
  was reused where it is met again deeper down, although OpenFGA may refuse the deeper path. It is now
  followed again and left to OpenFGA if it goes too deep. A fixed test covers it and fails without the
  change.

## The version before this one

Neither gap could show a hidden entity in the first version of the index. It declined every `and` and
`but not`, and the rules it did answer only add users, so a loop or a skipped path could at most deny.
Two tests now compare rings of groups and groups met again deeper down with OpenFGA. Both also pass
with the first version's `graph.rs`.

## Measurements

The Backstage harness's `measure.py` ran three times per arm, alternating, on one 4-vCPU VM at 10,000
entities. Its model was changed to `can_view: viewer from portal but not blocked`, with nobody
blocked. "Before" is the first version of the index, which left these checks to OpenFGA. Cells are
medians.

| Measure | Before | After |
|---|---|---|
| Uncached get, requests/s | 3,514 | 24,769 |
| Uncached get, p95 ms | 7.49 | 0.73 |
| Uncached filtered list, requests/s | 43.4 | 1,046 |
| Uncached filtered list, p95 ms | 443.6 | 22.3 |

The "after" runs predate the change for deeper paths and the merge of the effort branch. One run of the
final code gave 21,226 gets and 871 lists a second. I did not test whether that difference is noise.

Backstage was not run with an equivalent rule, so this is no comparison with it.

## What stays slow

Checks under a loop still ask OpenFGA. A portal whose groups contain each other, and whose
visibility uses `and` or `but not`, keeps the "before" speed for callers those groups don't admit.
