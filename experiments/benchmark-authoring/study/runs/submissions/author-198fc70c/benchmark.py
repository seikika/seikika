"""Benchmark to compare linear scan vs binary search insertion-point lookup.

The final stdout line must be a JSON object with a boolean named `qualifies`.
"""
import sys
import json
from pathlib import Path


def count_binary_search_reads(a, x):
    """Count reads in binary search for bisect_left."""
    lo = 0
    hi = len(a)
    reads = 0
    while lo < hi:
        reads += 1
        mid = (lo + hi) // 2
        if a[mid] < x:
            lo = mid + 1
        else:
            hi = mid
    return reads


def generate_lookups(length, num_points=40):
    """Generate lookup test cases for sequences of given length."""
    series = []
    num_points = min(40, max(20, length // 25_000))
    points = sorted(set(p for p in [int(i * length / num_points) for i in range(num_points + 1)] if 0 <= p <= length))
    
    for point in points:
        if point == 0:
            x = 0  # Should return 0 for x <= a[0]
        elif point == length:
            x = length  # Should return length for x > a[-1]
        else:
            x = point - 1 if point < length else length
        series.append((list(range(length)), x))
    
    return series


def main():
    # Test multiple sequence lengths
    test_lengths = [10_000, 100_000, 1_000_000]
    all_data = []
    
    total_baseline = 0
    total_candidate = 0
    
    for length in test_lengths:
        series = generate_lookups(length)
        baseline_reads_total = 0
        
        for s, x in series:
            # Baseline
            result = 0
            for i in range(length):
                baseline_reads_total += 1
                if s[i] >= x:
                    result = i
                    break
            else:
                baseline_reads_total += 1
                result = length
            all_data.append({
                "subject": "baseline",
                "sequence_length": length,
                "result": result
            })
        
        # Candidate
        candidate_reads_total = 0
        for s, x in series:
            reads = count_binary_search_reads(s, x)
            result = 0
            lo, hi = 0, length
            while lo < hi:
                mid = (lo + hi) // 2
                if s[mid] < x:
                    lo = mid + 1
                else:
                    hi = mid
            result = lo
            candidate_reads_total += reads
            all_data.append({
                "subject": "candidate",
                "sequence_length": length,
                "result": result,
                "reads": reads
            })
        
        total_baseline += baseline_reads_total
        total_candidate += candidate_reads_total
        print(f"Length {length}: baseline={baseline_reads_total}, candidate={candidate_reads_total}")
    
    baseline_avg = total_baseline / len([d for d in all_data if d["subject"] == "baseline"])
    candidate_avg = total_candidate / len([d for d in all_data if d["subject"] == "candidate"])
    strict = total_candidate < total_baseline
    
    json_output = {
        "qualifies": strict,
        "results": all_data,
        "summary": {
            "baseline_total_reads": total_baseline,
            "candidate_total_reads": total_candidate,
            "baseline_avg_reads": baseline_avg,
            "candidate_avg_reads": candidate_avg,
            "improvement_percent": 
                ((total_baseline - total_candidate) / total_baseline * 100)
                if total_baseline > 0 else None
        }
    }
    
    # Print JSON result
    print(json.dumps(json_output))


if __name__ == "__main__":
    main()
