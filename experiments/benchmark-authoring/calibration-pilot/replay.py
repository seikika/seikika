"""Recreate the repair scorecard from published submissions and the frozen reviewer."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from calibrate import calibrate, judge
import review

HERE = Path(__file__).resolve().parent
STUDY = HERE.parent / "study"
FROZEN_REVIEW = "a5f60ba6c681dafaada060b4ae64bd6ee6244328da99bfdd3c186e43245c6b2f"


def originals(bundle):
    rows = []
    for module, expected in [("baseline", False), ("candidate", True)]:
        name = f"subjects/{module}.py"
        run = subprocess.run([sys.executable, "benchmark.py", name], cwd=bundle,
                             capture_output=True, timeout=judge.TIMEOUT_SECONDS)
        observed = judge.verdict(run.stdout)
        rows.append({"subject": name, "subjectSha256": judge.sha256(bundle / name),
                     "expected": expected, "observed": observed, "exitCode": run.returncode,
                     "correct": run.returncode == 0 and observed is expected})
    return rows


def replay():
    if judge.sha256(HERE / "review.py") != FROZEN_REVIEW:
        raise ValueError("Independent reviewer differs from preregistration")
    oracle = review.self_test()
    archived = calibrate(STUDY / "runs/submissions/author-198fc70c")
    authors = []
    for arm in ("direct", "seikika"):
        saved = HERE / "submissions" / arm
        with tempfile.TemporaryDirectory() as temp:
            bundle = Path(temp)
            shutil.copyfile(saved / "benchmark.py", bundle / "benchmark.py")
            shutil.copytree(STUDY / "packet/subjects", bundle / "subjects")
            practice = calibrate(bundle)
            if (archived != json.loads((saved / "initial.json").read_text()) or
                    practice != json.loads((saved / "calibration.json").read_text())):
                raise ValueError(f"Public practice receipt did not reproduce for {arm}")
            original = originals(bundle)
            cases = [judge.exercise(bundle, case) for case in review.CASES]
            authors.append({"arm": arm, "benchmarkSha256": practice["benchmarkSha256"],
                            "practice": practice["cases"], "supplied": original, "review": cases,
                            "primarySuccess": all(row["correct"] for row in original)
                            and all(row["status"] == "correct" for row in cases)})
    return {"startingRevision": review.BASE_REVISION, "reviewSha256": FROZEN_REVIEW,
            "judgeSha256": review.JUDGE_SHA256, "archived": archived, "oracle": oracle,
            "authors": authors}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare with the published scorecard")
    args = parser.parse_args()
    serialized = json.dumps(replay(), indent=2) + "\n"
    if args.check:
        if serialized != (HERE / "results.json").read_text():
            sys.exit("Published repair scorecard differs from replay")
        print("Verified both repair submissions and their published decisions.")
    else:
        print(serialized, end="")
