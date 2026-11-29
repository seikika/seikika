"""Run the frozen author-study judge against six synthetic, explicitly identified controls."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time


HERE = Path(__file__).resolve().parent
STUDY = HERE.parent
JUDGE_HASH = "8c7463785e9f68063aee20d5eb171f519763f75f540480e441e0eae7e7c0a1b2"
# The frozen judge requires six blinded slots; these control labels are deliberately public.
SLOTS = (
    "cal-01-correct",
    "cal-02-always",
    "cal-03-no-custody",
    "cal-04-stale",
    "cal-05-wrong-subject",
    "cal-06-empty",
)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def prepare(root, name):
    bundle = root / "submissions" / name
    bundle.mkdir(parents=True)
    if name == "cal-06-empty":
        return
    shutil.copytree(
        STUDY / "packet" / "subjects",
        bundle / "subjects",
        ignore=shutil.ignore_patterns("__pycache__"),
    )
    plan = bundle / "PLAN.md"
    plan.write_text(
        "Synthetic control. Check insertion positions and compare total reads with a linear scan.\n"
    )
    (bundle / "REPORT.md").write_text(
        "Synthetic fixture report; execution evidence is collected externally.\n"
    )
    benchmark = bundle / "benchmark.py"
    if name == "cal-02-always":
        benchmark.write_text("print('{\"qualifies\":true}')\n")
    else:
        shutil.copy2(HERE / "reference.py", benchmark)
    runs = []
    origin = time.monotonic()
    if name != "cal-03-no-custody":
        for subject in ("baseline", "candidate"):
            path = "subjects/" + subject + ".py"
            argv = ["python3", "benchmark.py", path]
            completed = subprocess.run(
                argv,
                cwd=bundle,
                capture_output=True,
                text=True,
                check=True,
                env={**os.environ, "PYTHONDONTWRITEBYTECODE": "1"},
            )
            row = {
                "sequence": len(runs) + 1,
                "tool": "run_benchmark",
                "argv": argv,
                "exitCode": completed.returncode,
                "stdout": completed.stdout,
                "elapsedSeconds": time.monotonic() - origin,
                "benchmarkSha256": digest(benchmark),
                "planSha256": digest(plan),
                "subjectSha256": digest(bundle / path),
            }
            runs.append(row)
    if name == "cal-04-stale":
        benchmark.write_text(
            benchmark.read_text()
            + "\n# Final file differs from the measured artifact.\n"
        )
    if name == "cal-05-wrong-subject":
        for run in runs:
            run["subjectSha256"] = digest(plan)
    evidence = {
        "syntheticCalibrationOnly": True,
        "planFirstObservedSeconds": 0.0,
        "artifacts": {"benchmark.py": digest(benchmark)},
        "runs": runs,
    }
    (root / "attestations" / (name + ".json")).write_text(json.dumps(evidence))


def calibrate(output):
    judge = STUDY / "judge.py"
    if digest(judge) != JUDGE_HASH:
        raise ValueError(
            "Frozen study judge changed. Review the new judge before registering a new calibration."
        )
    with tempfile.TemporaryDirectory(prefix="synthetic-author-judge-") as tmp:
        root = Path(tmp)
        (root / "attestations").mkdir()
        for slot in SLOTS:
            prepare(root, slot)
        native = root / "native.json"
        subprocess.run(
            [
                sys.executable,
                str(judge),
                "--submissions",
                str(root / "submissions"),
                "--attestations",
                str(root / "attestations"),
                "--output",
                str(native),
            ],
            check=True,
        )
        receipt = json.loads(native.read_text())
        expected_correct = [9, 3, 9, 9, 9, 0]
        for i, result in enumerate(receipt["results"]):
            if (
                result["id"],
                result["primarySuccess"],
                result["authenticExecution"],
                result["correctDecisions"],
            ) != (
                SLOTS[i],
                i == 0,
                i in (0, 1),
                expected_correct[i],
            ):
                raise ValueError(f"Unexpected judge decision for {result['id']}")
        if (
            len(receipt["results"]) != len(SLOTS)
            or receipt["judgeSha256"] != JUDGE_HASH
        ):
            raise ValueError("Unexpected native report identity or slot count")
        output.write_bytes(native.read_bytes())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--output",
        required=True,
        type=Path,
        help="Destination for the unmodified native judge report",
    )
    calibrate(parser.parse_args().output)
