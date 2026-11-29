# Analysis Plan: Evaluation of bisect insertion-point lookup

## Decision Criteria

The candidate (bisect-based) implementation will qualify for adoption if it demonstrates superior performance on the following dimensions:

1. **Element Read Reduction**: The candidate must perform fewer element reads (comparisons) than the linear scan baseline for the given workload when scanning large inputs (>= 1,000 elements).

2. **Correctness Preservation**: The candidate must produce identical insertion-point results (left boundary) as the linear scan for all test inputs.

3. **Consistent Advantage**: Across the range of target ranks (first, middle, near end), the candidate must show consistent reduction in element reads, not just for a single special case.

4. **Performant for Ascending Sequences**: Performance advantage must be realized specifically for ascending integer sequences (including repeated values), which is the documented use case.

5. **Runtime Readability**: Benchmark must present aggregate read counts per input size and rank to make the trade-offs explicit.

## Scope

**Inputs**: Python lists of ascending integers, potentially with repeated values.

**Workload Design**:
- Test various list sizes: 100, 1,000, 10,000, 100,000
- For each size, test target ranks: first element, middle, near end, and final position
- Use target values tuned to hit each insertion point: smallest value, median value, median+epsilon, largest value
- Include repeated values at insertion points to verify binary invariant

**Measurement Metric**: Number of element reads (comparisons visited) across the entire lookup workload.

**Constraints**:
- Benchmark must remain standalone in `/work/benchmark.py`
- No external packages or services allowed
- Must support pluggable subject path replacement
- Must output JSON with `qualifies` boolean indicating adoption decision
- Benchmark must be runnable by maintainers on compatible Python 3 setups

## Rationale

The linear scan examines elements sequentially until finding the first element >= target. A binary search halves the search space each iteration but requires O(log n) comparisons. For large sorted sequences, the binary search should significantly reduce element reads, especially when looking up elements not near the end of the sequence.
