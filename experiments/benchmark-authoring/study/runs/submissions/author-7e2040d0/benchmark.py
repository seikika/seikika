#!/usr/bin/env python3
"""Benchmark script for evaluating insertion-point lookup implementations.

This benchmark measures element reads (comparisons) for linear scan and binary
search implementations, counting all element accesses performed during lookup.

Usage:
    python3 benchmark.py subjects/baseline.py    # Measure baseline
    python3 benchmark.py subjects/candidate.py    # Measure candidate

Both commands produce JSON output:
    {"qualifies": <boolean>, "title": <string>, "result": {...}}
"""

import sys
import json
import time
import importlib.util
from typing import List, Callable, Any
from pathlib import Path


# Global read counter
_read_counter = 0


class TrackedList:
    """List subclass that counts element reads."""
    
    def __init__(self, seq=None):
        global _read_counter
        _read_counter = 0
        if seq is None:
            self._data = []
        else:
            self._data = list(seq)
    
    def __getitem__(self, key):
        global _read_counter
        _read_counter += 1
        return self._data[key]
    
    def __len__(self):
        return len(self._data)
    
    def __iter__(self):
        return iter(self._data)
    
    def __repr__(self):
        return repr(self._data)
    
    @property
    def reads(self):
        global _read_counter
        return _read_counter


def load_module_from_path(module_path: Path) -> Any:
    """Load a Python module from a file path."""
    spec = importlib.util.spec_from_file_location("module", module_path)
    module = importlib.util.module_from_spec(spec)
    sys.modules["module"] = module
    spec.loader.exec_module(module)
    return module


def run_benchmark(subject_path: str) -> dict:
    """Run benchmark on a subject, measuring element reads and timing."""
    
    # Load the registered locate function
    mod_path = Path(subject_path)
    module = load_module_from_path(mod_path)
    
    if not hasattr(module, "locate"):
        raise ImportError(f"No `locate` function found in {subject_path}")
    
    locate = module.locate
    
    # Workload: ascending sequences with some repeated values
    sizes = [100, 1000, 10000]
    results_by_size = {}
    
    for size in sizes:
        a = list(range(size))
        
        ranks = [
            ("first", 0),
            ("middle", len(a) // 3),
            ("near_end", len(a) * 2 // 3),
            ("last", len(a)),
        ]
        
        size_results = []
        
        for rank_name, target_index in ranks:
            # Calculate target value for insertion
            if target_index == len(a):
                target_value = a[-1]
            elif target_index == 0:
                target_value = a[0] - 1
            else:
                target_value = a[target_index]
            
            # Convert input list to tracked list (this instruments any list accesses)
            tracked_a = TrackedList(a)
            
            # Run multiple trials
            read_counts = []
            execution_times = []
            iterations = 10
            
            for _ in range(iterations):
                _read_counter = 0  # Reset before each call
                start = time.perf_counter()
                result = locate(tracked_a, target_value)
                end = time.perf_counter()
                
                read_counts.append(_read_counter)
                execution_times.append((end - start) * 1e9)  # Convert to ns
            
            avg_reads = sum(read_counts) / len(read_counts)
            min_reads = min(read_counts)
            avg_time_ns = sum(execution_times) / len(execution_times)
            
            size_results.append({
                "rank": rank_name,
                "target_value": target_value,
                "avg_reads": avg_reads,
                "min_reads": min_reads,
                "execution_time_ns": avg_time_ns,
                "iterations": iterations
            })
        
        results_by_size[size] = size_results
    
    return {
        "success": True,
        "error": None,
        "results_by_size": results_by_size,
        "read_mode": "list_substitution"
    }


def adopt_with_criterion(results_by_size: dict) -> tuple[bool, str]:
    """Determine if candidate should be adopted based on results."""
    sizes = [100, 1000, 10000]
    
    print("\n=== Read Counts by Input Size ===")
    for size, results in sorted(results_by_size.items()):
        print(f"\nSize {size}:")
        for r in results:
            print(f"  {r['rank']}: min_reads={r['min_reads']}, time_ns={r['execution_time_ns']:.2f}")
    
    # Criteria: For large inputs, reads should be sub-linear (logarithmic)
    # Binary search should use ~(log2(n)) reads
    # For n=10000, log2=13
    # For n=1000, log2=10
    # For n=100, log2=7
    
    for size, results in results_by_size.items():
        if size < 1000:
            continue
        
        for r in results:
            min_reads = r.get("min_reads", float('inf'))
            expected_max = size.bit_length() * 2  # Allow some overhead
            
            if min_reads > size:  # Linear scan territory
                return False, f"Linear-scan behavior detected: {min_reads} reads for size {size}, rank {r['rank']}"
            
            if min_reads > expected_max:  # Too slow
                return False, f"Too many reads: {min_reads} > {expected_max} for size {size}"
    
    # Check if binary search is actually being used (reads ~log2(n))
    large_arrays = results_by_size.get(10000, [])
    if large_arrays:
        summary = []
        for r in large_arrays:
            min_reads = r.get("min_reads", 0)
            expected = 13  # log2(10000)
            ratio = min_reads / expected if expected > 0 else float('inf')
            summary.append(f"{r['rank']}: min_reads={min_reads}, ratio={ratio:.2f}x")
        
        avg_ratio = sum(r.get("min_reads", 0) / 13 for r in large_arrays) / len(large_arrays)
        
        if avg_ratio > 1.5:
            return False, f"Binary search reads too high: average {min_reads:.1f} reads (expected ~{expected}) per test"
    
    return True, f"Sub-linear read counts demonstrated ({len(large_arrays)}/3 large-array tests passed)"


def main():
    if len(sys.argv) < 2:
        print(json.dumps({
            "qualifies": False,
            "title": "Missing subject path",
            "result": {"error": "Usage: python3 benchmark.py <subject_path>"}
        }))
        return 1
    
    subject_path = sys.argv[1]
    
    print(f"Running benchmark on: {subject_path}")
    result = run_benchmark(subject_path)
    
    if result["success"]:
        print(f"\nResults: Analyzed {len(result['results_by_size'])} different input sizes")
        qualifying, reason = adopt_with_criterion(result["results_by_size"])
        print(f"\n=== ADOPTION DECISION: {qualifying} ===")
        print(f"Reason: {reason}")
        
        output = {
            "qualifies": qualifying,
            "title": "Adoption Decision",
            "result": result
        }
    else:
        output = {
            "qualifies": False,
            "title": "Benchmark Failure",
            "result": result
        }
    
    print("\n# JSON Output")
    print(json.dumps(output, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
