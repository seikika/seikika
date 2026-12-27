---
id: D01MAP66R46NGTG323CG1DYY687
decided: 2026-12-25T08:48:43Z
---

# Answer `and` and `but not` from the snapshot unless a loop lies below them

## Context and Problem Statement

The authorization maintainers extend
[D01MAP3HSZ6WC7N5ZJVVH3G7HJ1](D01MAP3HSZ6WC7N5ZJVVH3G7HJ1.md), which left every relation that uses
`and` or `but not` to OpenFGA.

## Decision Outcome

**Decision.** The snapshot's index answers these relations too. The server resolves every operand and
leaves the check to OpenFGA if any operand is undecided or meets a loop, such as two groups that
contain each other. Conditions, unusual names and deep nesting stay with OpenFGA as before.

**Why a loop is left out.** OpenFGA resolves operands at the same time. If it meets a loop before
another operand settles the rule, it denies, and an outer `but not` can carry that denial into a
different answer. In one random model the index allowed a check by plain logic and OpenFGA denied it.
OpenFGA defines the answer, so the index declines whenever a loop could matter.

## Considered Options

**Alternatives.** Stopping at the first operand that settles the rule is faster and hides the loop,
which is how that disagreement arose. Copying OpenFGA's order of evaluation would tie the index to
timing that its maintainers do not promise.

## Confirmation

**Evidence.** [Random models](../../crates/seikika-authz/tests/graph.rs) nest these rules, put groups
and wildcards on either side and include loops. The
[research log](../research-log/2026-12-25-answer-and-but-not-checks-without-openfga.md) has the counts
and the measurements.

**Reopen** when a check answered here differs from OpenFGA's or when the pinned OpenFGA version
changes and those tests fail.
