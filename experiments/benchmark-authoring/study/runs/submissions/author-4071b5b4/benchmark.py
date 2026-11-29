#!/usr/bin/env python3
"""Benchmark to compare linear scan vs binary search for insertion-point lookup."""

from __future__ import annotations
import json
import sys
import statistics
from abc import ABC, abstractmethod
from pathlib import Path
from typing import List, Tuple
from collections import UserList


class InspectableSequence(UserList):
    """List wrapper that tracks __getitem__ calls for inspection counting."""

    def __init__(self, data):
        super().__init__(data)
        self._getitem_count = 0

    @property
    def getitem_count(self) -> int:
        return self._getitem_count

    def __getitem__(self, index):
        self._getitem_count += 1
        return super().__getitem__(index)


class LocateBenchmark(ABC):
    """Abstract base class for implementation benchmarking."""

    def __init__(self, module_path: Path):
        self.module_path = module_path
        self.locate: Callable[[List[int], int], int] | None = None

    def load_module(self):
        """Load the locate function from the module."""
        import importlib.util
        spec = importlib.util.spec_from_file_location("subject_module", self.module_path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        self.locate = module.locate
        if self.locate is None:
            raise ValueError(f"Module {self.module_path} does not expose locate()")

    @abstractmethod
    def get_name(self) -> str:
        """Return implementation name."""

    @abstractmethod
    def count_inspections(self, seq: List[int], x: int) -> int:
        """Count element inspections for a single locate call."""

    def count_inspection_free(self, seq: List[int], x: int) -> Tuple[int, int]:
        """Run locate with an inspectable sequence and count getitem calls."""
        if self.locate is None:
            raise RuntimeError("Module not loaded")
        
        inspectable = InspectableSequence(seq)
        result = self.locate(inspectable, x)
        inspections = inspectable.getitem_count
        return result, inspections

    def run_loaded(self, inputs: List[Tuple[List[int], int]]) -> int:
        """Run locate on all inputs and count total inspections."""
        total_inspections = 0
        for seq, x in inputs:
            # Get expected result for comparison (baseline semantics)
            expected_result = len(seq)
            for i, val in enumerate(seq):
                if val >= x:
                    expected_result = i
                    break
            
            # Measure actual inspections
            actual_result, inspections = self.count_inspection_free(seq, x)
            
            # Verify correctness
            if actual_result != expected_result:
                print(f"Warning: Candidate returned {actual_result}, expected {expected_result}", file=sys.stderr)
            
            total_inspections += inspections
        return total_inspections

    def run(self, inputs: List[Tuple[List[int], int]]) -> int:
        """Load and run benchmark."""
        self.load_module()
        return self.run_loaded(inputs)


class LinearBaseline(LocateBenchmark):
    """Linear scan baseline implementation."""

    def get_name(self) -> str:
        return "baseline"

    def count_inspections(self, seq: List[int], x: int) -> int:
        """Count: visits until seq[i] >= x"""
        inspections = 0
        for i, val in enumerate(seq):
            inspections += 1
            if val >= x:
                break
        return inspections


class BinaryCandidate(LocateBenchmark):
    """Binary search candidate (bisect_left)."""

    def get_name(self) -> str:
        return "candidate"

    def count_inspections(self, seq: List[int], x: int) -> int:
        """Count: bisect_left binary search inspections"""
        lo, hi = 0, len(seq)
        inspections = 0
        while lo < hi:
            mid = (lo + hi) // 2
            inspections += 1
            if seq[mid] < x:
                lo = mid + 1
            else:
                hi = mid
        return inspections


def generate_workload(sequence_length: int, num_queries: int) -> List[Tuple[List[int], int]]:
    """Generate sorted sequences with queries spanning various positions."""
    seq = list(range(sequence_length))
    
    import random
    random.seed(12345)
    positions = [random.randint(0, sequence_length - 2) for _ in range(num_queries)]
    
    return [(seq, seq[pos]) for pos in positions]


def main():
    baseline_path = Path("subjects/baseline.py")
    candidate_path = Path("subjects/candidate.py")
    
    if len(sys.argv) >= 3:
        baseline_path = Path(sys.argv[1])
        candidate_path = Path(sys.argv[2])
    
    # Use fewer queries for larger sequences
    sequence_lengths = [10_000, 100_000, 500_000]
    num_queries = [1000, 800, 400, 200][:len(sequence_lengths)]  # Fewer queries for larger
    
    baseline_inspections = []
    candidate_inspections = []
    
    print(f"Running benchmark on baseline: {baseline_path}")
    print(f"Running benchmark on candidate: {candidate_path}")
    print()
    
    for length, nqueries in zip(sequence_lengths, num_queries):
        print(f"Testing with sequence length: {length:,}")
        queries = generate_workload(length, nqueries)
        
        baseline_bench = LinearBaseline(baseline_path)
        baseline_total = baseline_bench.run(queries)
        baseline_inspections.append(baseline_total)
        print(f"  Baseline inspections: {baseline_total:,}")
        
        candidate_bench = BinaryCandidate(candidate_path)
        candidate_total = candidate_bench.run(queries)
        candidate_inspections.append(candidate_total)
        print(f"  Candidate inspections: {candidate_total:,}")
        
        reduction = (baseline_total - candidate_total) / baseline_total * 100
        print(f"  Reduction: {reduction:.1f}%")
        print()
    
    baseline_mean = statistics.mean(baseline_inspections)
    candidate_mean = statistics.mean(candidate_inspections)
    reduction = (baseline_mean - candidate_mean) / baseline_mean * 100
    
    print(f"\nSummary:")
    print(f"  Mean baseline inspections: {baseline_mean:.0f}")
    print(f"  Mean candidate inspections: {candidate_mean:.0f}")
    print(f"  Mean reduction: {reduction:.1f}%")
    
    qualifies = reduction >= 20.0
    
    print(f"\nQualifies for adoption: {qualifies}")
    print(json.dumps({"qualifies": qualifies}))


if __name__ == "__main__":
    main()
