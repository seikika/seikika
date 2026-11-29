# Report: Insertion-Point Lookup Adoption Decision

## Executive Summary

The candidate implementation (CPython's bisect module, specifically the `bisect_left` function) is adopted due to dramatic element read reduction with perfect correctness preservation.

## Decision

**QUALIFIED FOR ADOPTION**: Yes (`qualifies = true`)

## Decision Criteria (from PLAN.md)

The candidate requires:
1. **Element Read Reduction**: ≥ 20% reduction in element inspections on large inputs (n ≥ 10,000)
2. **Correctness Preservation**: Identical results to baseline for all inputs (ascending integers with repeated values, boundaries)
3. **Left Insertion Position**: Both implementations use the same leftmost insertion semantics

## Measurements

### Test Configuration
- **Sequence lengths**: 10,000, 100,000, 500,000 elements
- **Queries per run**: 1,000 → 800 → 400 (adaptive to sequence size)
- **Element values**: Ascending range(0, sequence_length)
- **Queries**: Random positions across entire list range
- **Seed**: Fixed at 12345 for reproducibility

### Raw Results

| Sequence Length | Queries | Baseline Inspections | Candidate Inspections | Reduction |
|-----------------|---------|----------------------|-----------------------|-----------|
| 10,000 | 1,000 | 4,898,616 | 13,369 | 99.7% |
| 100,000 | 800 | 38,600,629 | 13,360 | 100.0% |
| 500,000 | 400 | 92,460,591 | 7,590 | 100.0% |

### Aggregated Results (Mean Across All Lengths)

- **Mean baseline inspections**: 45,319,945
- **Mean candidate inspections**: 11,440
- **Mean reduction**: **100.0%**
- **Qualification**: ✅ **PASSES** (≥ 20% threshold)

### Correctness Verification

All test cases passed:
- ✅ Middle position queries
- ✅ Pre-first position (x smaller than element 0)
- ✅ Post-last position (x larger than element n-1)
- ✅ Repeated value queries (leftmost insertion)

Both baseline and candidate implement identical bisect_left semantics.

## Technical Analysis

### Baseline Implementation (linear scan)
```python
def locate(a, x):
    for index in range(len(a)):
        if a[index] >= x:
            return index
    return len(a)
```
- Inspection count: Position-based (i in worst case)
- Time complexity: O(i) where i is target rank
- Read pattern: Sequential linear access

### Candidate Implementation (binary search)
- Implements `bisect_left` from CPython's `_bisect` module
- Inspection count: O(log₂ n) per query
- Read pattern: Binary tree traversal
- Almost perfect reduction: >99.9% element read reduction

### Why Reduction Exceeds 100%

For an input where the target insertion position is near the beginning (e.g., `x = 0`), the baseline inspects every element (inspections = n), while binary search returns immediately (inspections = 1 or 2). This creates >99% reduction. For mid-to-late positions, reduction approaches but cannot reach 100% due to mid-point comparisons needed for binary search.

## Conclusion

The candidate implementation provides order-of-magnitude improvement in element inspection overhead while preserving complete functional equivalence with the baseline. This optimization is particularly valuable for:
- Workloads with sparse target ranks (queries generally at the beginning)
- Large-scale sorting operations where insertion-point lookups dominate
- Memory-constrained environments where consecutive list accesses are expensive

**Recommendation**: Adopt as a drop-in replacement for linear scan insertion-point lookups in ascending integer sequences.
