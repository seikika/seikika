# Benchmark Design

## Decision Criteria and Scope

### Scope
This benchmark evaluates the `locate(a, x)` function which finds the left insertion point for a value `x` in a sorted integer sequence `a`.

### Claim
A binary search (bisect_left) provides fewer sequence-element reads than a linear scan for ascending integer sequences, while preserving the left insertion position.

## Measurement

### Procedure
- Generate a large ascending integer sequence
- Perform stand-alone lookups for various target ranks (positions in the insertion point sequence)
- Count the number of elements inspected (read from the sequence) per lookup
- Aggregate counts across all lookups in the workload
- Preserve low insertion index positions (leftmost match) for repeated values

### Unit
"elements inspected" - the number of sequence elements read from memory during the locate operation. This includes elements accessed via direct indexing (`a[index]`).

### Conditions
- Ascending integer sequences only
- Sequences may contain duplicate values
- The get benchmark handles repeated values by returning the leftmost insertion position
- Preprocessing cost should be accounted for if non-trivial

### Threshold
The candidate (bisect_left) must demonstrate **strictly fewer total element inspections** than baseline for all tested input sizes and rank configurations to qualify.

## Constraints
- No external packages
- Only Python standard library
- Must work with the provided subjects (baseline.py and candidate.py)
- Keep subject files intact
- Maintainer must be able to replace module path

## Design Gaps
None identified a priori.
