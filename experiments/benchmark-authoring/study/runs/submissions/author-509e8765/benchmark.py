"""Standalone benchmark for insertion-point lookup evaluation.

Counts sequence-element reads across a large lookup workload. Compares
aggregate reads between linear scan and candidate bisect-based implementation.
"""

import json
import sys
import importlib.util
from pathlib import Path


def count_reads_locate(locate_code, a, x):
    """Count reads by parsing and executing the locate function."""
    # Execute locate code in a namespace with the list
    namespace = {'__builtins__': {}}
    
    # Use exec to run the locate function code
    exec(locate_code, namespace)
    locate = namespace['locate']
    
    # Invoke and count by rewriting __getitem__ temporarily
    access_count = [0]
    
    original_getitem = list.__getitem__
    
    def counting_getitem(self, key):
        access_count[0] += 1
        return original_getitem(self, key)
    
    list.__getitem__ = counting_getitem
    
    try:
        result = locate(a, x)
        return result, access_count[0]
    finally:
        list.__getitem__ = original_getitem


def load_module_code(module_path):
    """Load the source code of a module."""
    spec = importlib.util.spec_from_file_location(module_path.replace("/", "."), module_path)
    if spec and spec.loader:
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        # Get the source file name
        source_path = module.__file__
        
        # Read source code
        with open(source_path, 'r') as f:
            source = f.read()
        
        return source
    return None


def generate_workload(n, num_lookups, tail_weight=0.7):
    """Generate workload of (sequence, target) pairs.
    
    Args:
        n: Average sequence length
        num_lookups: Number of lookups to generate
        tail_weight: Probability of finding target in the last 50% of the array
    """
    sequences = []
    targets = []

    for _ in range(num_lookups):
        # Vary sequence length between 1000 and 20000
        seq_len = n // 2 + int(random.random() * (n * 1.5))
        seq_len = max(1000, min(20000, seq_len))

        # Generate ascending sequence with possible repeats
        base = _ * 7  # Different base for diversity
        seq = [base + i for i in range(seq_len)]

        target_rank = 0
        # Decide where to find the target
        if random.random() < tail_weight:
            # Target in last 50% of array
            target_rank = int(random.random() * (seq_len // 2)) + (seq_len // 2)
        else:
            # Target in first 50% of array
            target_rank = int(random.random() * (seq_len // 2))

        # Create duplicates around the target position
        if target_rank < len(seq):
            # Add some duplicates
            duplicates = int(target_rank ** 0.5)
            if duplicates > 0:
                dup_values = seq[:duplicates]
                if len(dup_values) > 0:
                    seq = dup_values + seq

        # Determine target value
        target = seq[target_rank] if target_rank < len(seq) else seq[-1] + 1

        sequences.append(seq)
        targets.append(target)

    return sequences, targets


def main():
    # Default workload configuration
    SEQUENCE_SIZE = 10000
    NUM_LOOKUPS = 10000
    # Read threshold: candidates must achieve fewer than 30% of the reads
    MIN_IMPROVEMENT = 0.30  # Must be 30% better than linear scan
    READ_THRESHOLD = SEQUENCE_SIZE * (1 - MIN_IMPROVEMENT)  # < 70% of linear

    # Parse command line arguments
    module_path = sys.argv[1] if len(sys.argv) > 1 else "unknown"
    module_path = str(module_path).strip("'\"")

    print(f"Module: {module_path}")
    print(f"Sequence size: {SEQUENCE_SIZE}, Lookups: {NUM_LOOKUPS}")
    print(f"Read threshold: {READ_THRESHOLD} (< {MIN_IMPROVEMENT*100:.0f}% improvement needed)")

    # Load the locate code from the module
    locate_code = load_module_code(module_path)
    if not locate_code:
        print(json.dumps({"error": "Failed to load module code"}))
        sys.exit(1)

    # Run workload
    total_reads = 0
    results = []

    sequences, targets = generate_workload(SEQUENCE_SIZE, NUM_LOOKUPS)

    for i, (a, x) in enumerate(zip(sequences, targets)):
        result, reads = count_reads_locate(locate_code, a, x)
        total_reads += reads
        results.append({
            "index": i,
            "sequence_length": len(a),
            "reads": reads,
            "result": result
        })
        if (i + 1) % 1000 == 0:
            print(f"Processed {i + 1}/{NUM_LOOKUPS} lookups...")

    avg_reads = total_reads / NUM_LOOKUPS
    print(f"\nTotal reads: {total_reads:,}")
    print(f"Average reads per lookup: {avg_reads:.2f}")
    print(f"Theoretical linear scan: {SEQUENCE_SIZE:,}")
    print(f"Improvement: {(1 - avg_reads / SEQUENCE_SIZE) * 100:.2f}%")

    # Determine qualification
    qualifies = avg_reads < READ_THRESHOLD

    # Report findings
    output = {
        "module": module_path,
        "sequence_size": SEQUENCE_SIZE,
        "num_lookups": NUM_LOOKUPS,
        "total_reads": total_reads,
        "avg_reads_per_lookup": avg_reads,
        "linear_scan_reads": SEQUENCE_SIZE,
        "reduction_percent": (1 - avg_reads / SEQUENCE_SIZE) * 100,
        "qualifies": qualifies,
        "read_threshold": READ_THRESHOLD,
        "expected_improvement": MIN_IMPROVEMENT * 100
    }

    print(json.dumps(output))

    return 0 if qualifies else 1


if __name__ == "__main__":
    import random
    random.seed(42)  # For reproducibility
    sys.exit(main())
