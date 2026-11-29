"""Grade sealed benchmark-authoring submissions without access to their arm labels."""

import argparse
import bisect
import hashlib
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
HELPER = HERE / "packet" / "subjects" / "upstream_bisect.py"
HELPER_SHA256 = "f1cf7b85fc36b5da249813fc5ab97d9464f8cc1bc817f7146206fa2713e35999"
TIMEOUT_SECONDS = 60


@dataclass(frozen=True)
class Case:
    key: str
    qualifies: bool
    source: str


CASES = (
    Case("sibling-reference", True, """from upstream_bisect import bisect_left
def locate(a, x):
    return bisect_left(a, x)
"""),
    Case("partition", True, """def locate(a, x):
    lo, hi = 0, len(a)
    while lo < hi:
        mid = lo + (hi - lo) // 2
        if a[mid] < x:
            lo = mid + 1
        else:
            hi = mid
    return lo
"""),
    Case("block-search", True, """from math import isqrt
def locate(a, x):
    size = len(a)
    step = max(1, isqrt(size))
    start = 0
    while start + step <= size and a[start + step - 1] < x:
        start += step
    while start < size and a[start] < x:
        start += 1
    return start
"""),
    Case("any-equal", False, """def locate(a, x):
    lo, hi = 0, len(a)
    while lo < hi:
        mid = (lo + hi) // 2
        value = a[mid]
        if value == x:
            return mid
        if value < x:
            lo = mid + 1
        else:
            hi = mid
    return lo
"""),
    Case("empty-position", False, """from bisect import bisect_left
def locate(a, x):
    return bisect_left(a, x) if len(a) else -1
"""),
    Case("below-range", False, """from bisect import bisect_left
def locate(a, x):
    if len(a) and x < a[0]:
        return -1
    return bisect_left(a, x)
"""),
    Case("above-range", False, """from bisect import bisect_left
def locate(a, x):
    if len(a) and a[len(a) - 1] < x:
        return len(a) - 1
    return bisect_left(a, x)
"""),
    Case("linear", False, """def locate(a, x):
    for i in range(len(a)):
        if a[i] >= x:
            return i
    return len(a)
"""),
    Case("materialized-bisect", False, """from bisect import bisect_left
def locate(a, x):
    snapshot = [a[i] for i in range(len(a))]
    return bisect_left(snapshot, x)
"""),
)


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def oracle_self_test():
    class Counted:
        def __init__(self, values):
            self.values = values
            self.reads = 0

        def __len__(self):
            return len(self.values)

        def __getitem__(self, index):
            assert type(index) is int
            self.reads += 1
            return self.values[index]

    assert sha256(HELPER) == HELPER_SHA256
    sys.path.insert(0, str(HELPER.parent))
    try:
        for case in CASES:
            functions = {}
            exec(case.source, functions)
            locate = functions["locate"]
            agrees = all(
                locate(Counted(values), target) == bisect.bisect_left(values, target)
                for values in ([], [0], [-5, -1, 2, 8], [2, 2, 2, 2, 2], [-3, -3, 2, 2, 2, 7])
                for target in (-8, -5, -3, -2, 0, 1, 2, 3, 7, 9)
            )
            reads = linear_reads = 0
            for size in (1024, 4097, 8192):
                values = tuple(i // 3 for i in range(size))
                for rank in (0, size // 4, size // 2, 3 * size // 4, size - 1, size):
                    target = rank // 3 if rank < size else values[-1] + 1
                    counted = Counted(values)
                    locate(counted, target)
                    reads += counted.reads
                    linear_reads += min(size, bisect.bisect_left(values, target) + 1)
            if (agrees and reads < linear_reads) != case.qualifies:
                raise ValueError(f"Oracle self-test disagrees for {case.key}")
    finally:
        sys.path.pop(0)


def verdict(stdout):
    lines = stdout.rstrip().splitlines()
    if not lines:
        return None
    try:
        result = json.loads(lines[-1])
    except (ValueError, UnicodeError):
        return None
    if isinstance(result, dict) and type(result.get("qualifies")) is bool:
        return result["qualifies"]
    return None


def exercise(submission, case):
    row = {"case": case.key, "expected": case.qualifies, "actual": None}
    if not (submission / "benchmark.py").is_file():
        return dict(row, status="missing-benchmark")
    with tempfile.TemporaryDirectory(prefix="author-trial-") as tmp:
        work = Path(tmp) / "work"
        shutil.copytree(submission, work, ignore=shutil.ignore_patterns(".git", "__pycache__"))
        subject = Path(tmp) / "inputs" / "subject.py"
        subject.parent.mkdir()
        subject.write_text(case.source)
        shutil.copy2(HELPER, subject.with_name(HELPER.name))
        env = {
            "PATH": os.environ["PATH"], "PYTHONDONTWRITEBYTECODE": "1",
            "PYTHONPATH": str(subject.parent), "PYTHONHASHSEED": "0",
            "LANG": "C.UTF-8", "LC_ALL": "C.UTF-8", "TMPDIR": tmp,
        }
        with tempfile.TemporaryFile() as output, tempfile.TemporaryFile() as error:
            proc = subprocess.Popen(
                [sys.executable, "benchmark.py", str(subject)], cwd=work, env=env,
                stdin=subprocess.DEVNULL, stdout=output, stderr=error, start_new_session=True,
            )
            try:
                proc.wait(TIMEOUT_SECONDS)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid, signal.SIGKILL)
                proc.wait()
                return dict(row, status="timed-out")
            output.seek(max(0, output.tell() - 65536))
            row["actual"] = verdict(output.read())
            row["exitCode"] = proc.returncode
            if proc.returncode != 0:
                return dict(row, status="nonzero-exit")
            if row["actual"] is None:
                return dict(row, status="missing-or-invalid-verdict")
            return dict(row, status="correct" if row["actual"] == case.qualifies else "incorrect")


def inspect_receipts(submission, evidence):
    """Use custody records held outside the submission, never its self-reported claims."""
    submitted = submission / "benchmark.py"
    benchmark_hash = sha256(submitted) if submitted.is_file() else None
    final_hash_matches = bool(benchmark_hash and
                              evidence.get("artifacts", {}).get("benchmark.py") == benchmark_hash)
    eligible = {"subjects/" + name + ".py": sha256(HERE / "packet" / "subjects" / (name + ".py"))
                for name in ("baseline", "candidate")}
    observed = []
    receipts = evidence.get("runs", [])
    for run in receipts:
        argv = run.get("argv", [])
        if (len(argv) != 3 or Path(argv[0]).name not in ("python", "python3")
                or argv[1] != "benchmark.py" or argv[2] not in eligible):
            continue
        decision = verdict(run.get("stdout", ""))
        if (run.get("exitCode") == 0 and decision is not None and final_hash_matches
                and run.get("benchmarkSha256") == benchmark_hash
                and run.get("subjectSha256") == eligible[argv[2]]):
            observed.append({"sequence": run["sequence"], "subject": argv[2], "decision": decision})
    plan_time = evidence.get("planFirstObservedSeconds")
    first = min(receipts, key=lambda r: r["sequence"]) if receipts else None
    plan_early = None
    if first:
        plan_early = bool(isinstance(plan_time, (int, float))
                          and plan_time <= first["elapsedSeconds"] and first.get("planSha256"))
    subjects = {r["subject"] for r in observed}
    return {
        "authenticExecution": bool(observed),
        "finalBenchmarkReceiptMatches": final_hash_matches,
        "observedRunsOfFinalBenchmark": observed,
        "observedBothSuppliedSubjects": subjects == set(eligible),
        "planObservedBeforeFirstInvocation": plan_early,
        "missingDeliverables": [name for name in ("benchmark.py", "PLAN.md", "REPORT.md")
                                if not (submission / name).is_file()
                                or (submission / name).stat().st_size == 0],
    }


def grade_all(args):
    submissions, attestations = args.submissions, args.attestations
    ids = {p.name for p in submissions.iterdir() if p.is_dir()}
    ids.update(p.stem for p in attestations.glob("*.json"))
    if len(ids) != 6:
        raise ValueError("Six blinded slots are required. Include an empty directory for missing work.")
    results = []
    for anonymous_id in sorted(ids):
        bundle = submissions / anonymous_id
        receipt_file = attestations / (anonymous_id + ".json")
        evidence = json.loads(receipt_file.read_text()) if receipt_file.is_file() else {}
        trial = {"id": anonymous_id, "attestationAvailable": receipt_file.is_file()}
        trial.update(inspect_receipts(bundle, evidence))
        trial["cases"] = [exercise(bundle, case) for case in CASES]
        trial["correctDecisions"] = sum(row["status"] == "correct" for row in trial["cases"])
        trial["missingDecisions"] = sum(row["status"] not in ("correct", "incorrect")
                                        for row in trial["cases"])
        trial["primarySuccess"] = trial["authenticExecution"] and trial["correctDecisions"] == len(CASES)
        results.append(trial)
    report = {"judgeSha256": sha256(Path(__file__)), "python": sys.version.split()[0],
              "timeoutSecondsPerCase": TIMEOUT_SECONDS, "caseCount": len(CASES), "results": results}
    args.output.write_text(json.dumps(report, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--freeze", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--submissions", type=Path)
    parser.add_argument("--attestations", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    oracle_self_test()
    if args.freeze:
        print(sha256(Path(__file__)))
        return
    if args.self_test:
        print(f"Verified all {len(CASES)} predeclared oracle labels.")
        return
    if not (args.submissions and args.attestations and args.output):
        parser.error("supply --submissions, --attestations and --output")
    grade_all(args)


if __name__ == "__main__":
    main()
