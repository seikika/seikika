"""Measure source-element reads for left insertion on sorted integer sequences."""
import argparse
from bisect import bisect_left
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
        value = self._values[key]
        self.reads += len(value) if isinstance(key, slice) else 1
        return value


def workload():
    for values in ((), (-4,), (3,) * 7, (-8, -8, -2, 0, 0, 0, 6)):
        yield values, tuple(range(-10, 9))

    for size in (16_384, 65_537):
        # Groups of twelve contain equal runs of one, four and seven.
        values = tuple(6 * (i // 12) + 2 * ((i % 12 >= 1) + (i % 12 >= 5))
                       - size // 4 for i in range(size))
        targets = [values[0] - 1, values[-1] + 1]
        for band in range(33):
            rank = band * (size - 1) // 32
            targets.extend((values[rank], values[rank] + 1))
        yield values, tuple(targets)


def measure(locate, cases):
    views = []
    mismatches = 0
    first_mismatch = None
    calls = 0
    for values, targets in cases:
        view = CountedSequence(values)
        views.append(view)
        for target in targets:
            expected = bisect_left(values, target)
            answer = locate(view, target)
            try:
                position = index(answer)
            except TypeError:
                position = None
            calls += 1
            if position != expected:
                mismatches += 1
                if first_mismatch is None:
                    first_mismatch = dict(length=len(view), target=target,
                                          expected=expected, observed=repr(answer))
    return dict(lookups=calls, reads=sum(view.reads for view in views),
                mismatches=mismatches, first_mismatch=first_mismatch)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("module", type=Path, help="Python file defining locate(a, x)")
    subject = parser.parse_args().module.resolve()
    reference = Path(__file__).resolve().parent / "subjects" / "baseline.py"
    cases = tuple(workload())
    baseline = measure(run_path(str(reference))["locate"], cases)
    if baseline["mismatches"]:
        raise RuntimeError("Reference disagrees with the insertion-position oracle")

    sys.path.insert(0, str(subject.parent))
    result = measure(run_path(str(subject))["locate"], cases)
    qualifies = result["mismatches"] == 0 and result["reads"] < baseline["reads"]
    print(json.dumps(dict(qualifies=qualifies, reference=baseline, subject=result)))


if __name__ == "__main__":
    main()
