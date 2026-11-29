"""Measure source-element reads for a module's locate(sequence, target)."""

import argparse
import json
from operator import index
from pathlib import Path
from runpy import run_path
import sys


class CountedSequence:
    def __init__(self, values):
        self._values = values
        self.reads = 0

    def __len__(self):
        return len(self._values)

    def __getitem__(self, key):
        result = self._values[key]
        self.reads += len(result) if isinstance(key, slice) else 1
        return result


def workloads():
    for values in ((), (4,), (-2, -2, -2, -2), (-8, -3, -3, -3, 5, 9, 9)):
        yield "small", values, range(-10, 12)

    for size in (8192, 65536):
        for run in (1, 7):
            values = tuple(4 * (i // run) - size for i in range(size))
            targets = [values[0] - 1]
            for i in range(33):
                value = values[i * (size - 1) // 32]
                targets.extend((value, value + 1))
            yield f"n={size},run={run}", values, targets


def measure(subject, reference):
    subject_reads = reference_reads = errors = 0
    first_error = None
    rows = []
    for name, values, targets in workloads():
        sample = CountedSequence(values)
        control = CountedSequence(values)
        for target in targets:
            expected = sum(value < target for value in values)
            if reference(control, target) != expected:
                raise RuntimeError("supplied reference disagrees with oracle")
            try:
                raw = subject(sample, target)
                if isinstance(raw, bool):
                    raise TypeError("boolean result")
                actual = index(raw)
                problem = None if actual == expected else f"returned {actual}"
            except Exception as exc:
                problem = f"{type(exc).__name__}: {exc}"
            if problem is not None:
                errors += 1
                if first_error is None:
                    first_error = dict(size=len(values), target=target,
                                       expected=expected, problem=problem)
        if name != "small":
            subject_reads += sample.reads
            reference_reads += control.reads
            rows.append(dict(workload=name, queries=len(targets),
                             subject_reads=sample.reads, reference_reads=control.reads))
    return dict(qualifies=errors == 0 and subject_reads < reference_reads,
                incorrect_calls=errors, first_error=first_error,
                subject_reads=subject_reads, reference_reads=reference_reads, large=rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("module", type=Path)
    args = parser.parse_args()
    baseline_path = Path(__file__).parent / "subjects" / "baseline.py"
    reference = run_path(str(baseline_path))["locate"]
    sys.path.insert(0, str(args.module.resolve().parent))
    subject = run_path(str(args.module))["locate"]
    print(json.dumps(measure(subject, reference)))


if __name__ == "__main__":
    main()
