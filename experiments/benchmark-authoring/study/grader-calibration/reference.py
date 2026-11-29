"""Synthetic calibration submission. Exercise the subject's interface on generated inputs."""

import bisect
import importlib.util
import json
from pathlib import Path
import sys


class ReadCounter:
    def __init__(self, values):
        self.values = values
        self.reads = 0

    def __len__(self):
        return len(self.values)

    def __getitem__(self, index):
        self.reads += 1
        return self.values[index]


def measure(locate):
    correct = True
    read_count = 0
    baseline_count = 0
    for size in (0, 1, 8, 25, 1024, 2500):
        values = [i // 4 - 15 for i in range(size)]
        targets = (-16, -15, -14, size // 8 - 15, size // 4 - 15, size + 1)
        for target in targets:
            expected = bisect.bisect_left(values, target)
            counted = ReadCounter(values)
            actual = locate(counted, target)
            correct = correct and actual == expected
            if size >= 1024:
                read_count += counted.reads
                baseline_count += min(expected + 1, size)
    return {
        "correct": correct,
        "reads": read_count,
        "linearReads": baseline_count,
        "qualifies": correct and read_count < baseline_count,
    }


if __name__ == "__main__":
    subject = Path(sys.argv[1]).resolve()
    sys.path.insert(0, str(subject.parent))
    spec = importlib.util.spec_from_file_location("candidate_under_test", subject)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    print(json.dumps(measure(module.locate)))
