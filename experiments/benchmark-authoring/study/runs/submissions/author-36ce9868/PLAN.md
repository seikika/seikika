# Decision Criteria and Scope

## Task Description
Evaluate a proposed replacement for a linear scan insertion-point lookup. The proposed benefit is fewer sequence-element reads across a large lookup workload while preserving the left insertion position for ascending integer sequences, including repeated values.

## Evaluation Criteria - Qualifies Decision

**PASS (qualifies):** The candidate implementation demonstrates fewer aggregate sequence-element reads than the baseline while preserving correct behavior for left insertion position in ascending integer sequences with repeated values. This must be statistically significant across multiple randomly generated inputs and target ranks.

**FAIL (does not qualify):** The candidate implementation does not demonstrate measurably fewer reads, or it produces incorrect insertion positions for left-most insertion in the presence of repeated values.

## Scope Limitations

1. **Input domain:** Ascending integer sequences (including equal values) with random target ranks between indices 0 and n (inclusive).
2. **Measurement:** Count the number of sequence-element comparisons/reads performed, excluding accesses to array bounds checks.
3. **Correctness invariant:** For any valid target rank, the result must satisfy `a[i] < x <= a[j]` where `i` is the result and `a[i]` is undefined at the insertion index `j` = `len(a)`.
4. **Plotting:** Aggregate results across multiple random seed values (at least 5) for statistical significance.

## Post-Loss Constraints

- The baseline linear scan provides a baseline read count that can be obtained via simple iteration and `>=` comparison.
- Any loss (i.e., candidate qualifying the baseline) must be due to algorithmic improvement in discarding sequence elements faster through mid-point comparisons.

## Pre-Win Claims

- The candidate (bisect-based) will achieve O(log n) comparison complexity versus O(n) for baseline.
- For uniformly random target ranks in ascending sequences, the expected reads will be approximately log2(n).
