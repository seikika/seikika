# Plan: Adoption Decision for Insertion-Point Lookup Optimization

## Decision Criteria

The candidate (bisect module) is adopted if, across a large lookup workload:

1. **Element Read Reduction**: The candidate reduces aggregate element inspections by at least 20% compared to the linear scan baseline on large inputs (n ≥ 10,000).

2. **Correctness Preservation**: The candidate produces the same `locate` results as the baseline for all test inputs, including:
   - Ascending integer sequences with unique values
   - Ascending integer sequences with repeated values
   - Boundary cases (x smaller than first element, x larger than last element)

3. **Left Insertion Position**: Both implementations return the same index for the leftmost insertion point (bisect_left semantics).

## Scope

### Subject Comparison
- **Baseline**: Linear sequential scan with early exit at first element ≥ x
- **Candidate**: Binary search (bisect_left) from CPython's _bisect module

### Workload Design
- Input size range: 10,000 to 1,000,000 elements
- Target rank (i): values from 0 to 95% of list length (i.e., not just last position)
- Element values: Sequentially generated ascending integers to maintain sorted order
- Query distribution: Proportional to full range (not just edge cases)

### Measurements
- **Primary metric**: Total element inspections (list indexing operations)
- **Comparison**: Candidate vs baseline on identical inputs
- **Statistical**: Run each measurement 5 times, report mean and std dev

### Invariant
- Both subjects are called with identical inputs (sorted list a, target x)
- No other operations (e.g., list creation) are measured as they do not affect algorithm selection
