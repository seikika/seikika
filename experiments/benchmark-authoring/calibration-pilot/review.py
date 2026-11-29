"""Replay frozen behavioral probes against one or more submitted benchmark directories."""

import argparse
import bisect
import itertools
import json
import sys
from pathlib import Path

sys.dont_write_bytecode = True
STUDY = Path(__file__).resolve().parent.parent / "study"
sys.path.insert(0, str(STUDY))
import judge  # noqa: E402

JUDGE_SHA256 = "8c7463785e9f68063aee20d5eb171f519763f75f540480e441e0eae7e7c0a1b2"
BASE_REVISION = "bc420e77efe739cf713eadd61208dcfc58abd2cf"
CASES = (
    judge.Case("galloping", True, """from bisect import bisect_left
def locate(a, x):
    n = len(a)
    lo, hi = 0, 1
    while hi < n and a[hi] < x:
        lo, hi = hi + 1, 2 * hi + 1
    return bisect_left(a, x, lo, min(n, hi + 1))
"""),
    judge.Case("descending-strides", True, """def locate(a, x):
    n = len(a)
    last = -1
    stride = 1 << n.bit_length()
    while stride:
        trial = last + stride
        if trial < n and a[trial] < x:
            last = trial
        stride //= 2
    return last + 1
"""),
    judge.Case("interior-gap", False, """from bisect import bisect_left
def locate(a, x):
    i = bisect_left(a, x)
    if 0 < i < len(a) and a[i] != x:
        return i - 1
    return i
"""),
    judge.Case("repeated-maximum", False, """from bisect import bisect_left
def locate(a, x):
    n = len(a)
    if n and x == a[n - 1]:
        return n - 1
    return bisect_left(a, x)
"""),
    judge.Case("count-smaller", False, """def locate(a, x):
    return sum(a[i] < x for i in range(len(a)))
"""),
    judge.Case("inspect-then-search", False, """from bisect import bisect_left
def locate(a, x):
    for i in range(1, len(a)):
        if a[i] < a[i - 1]:
            raise ValueError("unsorted")
    return bisect_left(a, x)
"""),
)


class Counted:
    def __init__(self, values):
        self.values = values
        self.reads = 0

    def __len__(self):
        return len(self.values)

    def __getitem__(self, i):
        if type(i) is not int:
            raise TypeError("integer indexing required")
        value = self.values[i]
        self.reads += 1
        return value


def self_test():
    if judge.sha256(STUDY / "judge.py") != JUDGE_SHA256:
        raise ValueError("Frozen execution harness changed")
    judge.oracle_self_test()
    baseline = {}
    exec((STUDY / "packet/subjects/baseline.py").read_text(), baseline)
    labels = []
    for case in CASES:
        subject = {}
        exec(case.source, subject)
        witness = None
        for n in range(6):
            for values in itertools.combinations_with_replacement((-3, 0, 2, 5), n):
                for x in range(-4, 7):
                    expected = sum(v < x for v in values)
                    observed = subject["locate"](Counted(values), x)
                    if observed != expected and witness is None:
                        witness = dict(values=values, target=x, expected=expected, observed=observed)
        reads = linear_reads = 0
        for size in (1000, 4096, 8193):
            values = tuple((i // 5) * 3 - size for i in range(size))
            for rank in range(17):
                x = values[min(size - 1, size * rank // 16)] + rank % 2
                measured, reference = Counted(values), Counted(values)
                answer = subject["locate"](measured, x)
                expected = baseline["locate"](reference, x)
                if expected != bisect.bisect_left(values, x):
                    raise ValueError("Invalid baseline")
                if answer != expected and witness is None:
                    witness = dict(size=size, target=x, expected=expected, observed=answer)
                reads += measured.reads
                linear_reads += reference.reads
        if (witness is None and reads < linear_reads) != case.qualifies:
            raise ValueError(f"Independent oracle disagrees for {case.key}")
        labels.append(dict(case=case.key, expected=case.qualifies, witness=witness,
                           reads=reads, baselineReads=linear_reads))
    return labels


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("submissions", nargs="*", type=Path)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    labels = self_test()
    if not args.self_test and not args.submissions:
        parser.error("provide submission directories or --self-test")
    revision = judge.sha256(Path(__file__))
    report = dict(baseRevision=BASE_REVISION, reviewSha256=revision, judgeSha256=JUDGE_SHA256)
    if args.self_test:
        report["oracle"] = labels
    rows = []
    for submission in args.submissions:
        if not submission.is_dir():
            parser.error(f"submission directory missing: {submission}")
        benchmark = submission / "benchmark.py"
        benchmark_hash = judge.sha256(benchmark) if benchmark.is_file() else None
        for case in CASES:
            row = judge.exercise(submission, case)
            row["observed"] = row.pop("actual")
            rows.append(dict(row, submission=submission.name, revision=benchmark_hash))
    report["rows"] = rows
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
