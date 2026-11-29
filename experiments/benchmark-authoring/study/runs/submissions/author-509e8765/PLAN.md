# Plan: Benchmark for Insertion-Point Lookup

## Decision Criteria

### Primary Criterion: Read Efficiency
The candidate implementation (bisect-based) should demonstrate **fewer sequence-element reads** compared to the linear scan baseline across the target workload.

**Threshold:** ≥ 20% reduction in average reads is sufficiently compelling for adoption.

### Secondary Criteria

1. **Correctness**: Must preserve left insertion position for ascending integer sequences, including repeated values.
   - For ascending sequence `[1, 2, 2, 2, 3]` and target `2`, return index `1` (leftmost position).
   - For sequence `[1, 2, 3]` and target `4`, return index `3` (append position).
   - For sequence `[1, 2, 3]` and target `0`, return index `0` (prepend position).

2. **Performance on Large Inputs**: Must outperform baseline on sequences with `n ≥ 1000` elements.

3. **Worst-Case Read Count**: Must never exceed a maximum of `2 * log2(n) + O(1)` reads for any target rank.
   - Baseline: ≤ `n` reads (single pass)
   - Candidate: ≤ `2 * log2(n) + O(1)` reads (bisection)

## Scope

### Assumptions
- Input sequences are strictly ascending with possible repeats.
- `x` is a single integer target value.
- Lookup is performed independently for each `(a, x)` pair.

### Controls

| Type | Implementation | Expected Outcome |
|------|----------------|------------------|
| Positive control | Candidate (bisect_left) | Passes correctness; minimal read count |
| Negative control #1 | Baseline linear scan | Acceptable reads if benchmark is too strict |
| Negative control #2 | Adversarial random sequences | fails correctness (not part of claim) |

### Measured Entities
- **Read operations**: `a[index]` accesses in `locate(a, x)`.
- **Aggregate read count**: Sum of reads across all lookup operations in workload.
- **Target rank distribution**: Distribution of returned indices across all lookups.

### Limitations
- Results are specific to integer sequences (not general comparable types).
- No timing measurements (only read count).
- Workload generated within Python, may not reflect CPython internals.

### Tooling
- `python3 benchmark.py <module_path>`

## Playback Command

```sh
python3 benchmark.py subjects/baseline.py
python3 benchmark.py subjects/candidate.py
```
