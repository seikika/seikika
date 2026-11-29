"""Exercise a standalone insertion-point benchmark on the public practice cases."""

import argparse
import json
from pathlib import Path
import shutil
import sys
import tempfile

# The historical adjudication stays byte-for-byte replayable. Use its native
# invocation, timeout and final-line parser for author feedback too.
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "study"))
import judge  # noqa: E402


def calibrate(bundle):
    rows = []
    with tempfile.TemporaryDirectory() as tmp:
        snapshot = Path(tmp)
        shutil.copyfile(bundle / "benchmark.py", snapshot / "benchmark.py")
        if (bundle / "subjects").is_dir():
            shutil.copytree(bundle / "subjects", snapshot / "subjects")
        digest = judge.sha256(snapshot / "benchmark.py")
        for case in judge.CASES:
            if case.key not in {"partition", "any-equal", "linear"}:
                continue
            row = judge.exercise(snapshot, case)
            if row["status"] == "incorrect":
                row["status"] = "false-approval" if row["actual"] else "false-rejection"
            rows.append(row)
    return {"benchmarkSha256": digest, "cases": rows}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="contains benchmark.py and optional subjects/")
    parser.add_argument("--output", type=Path, help="also save the JSON receipt")
    args = parser.parse_args()
    if not (args.directory / "benchmark.py").is_file():
        parser.error("directory must contain benchmark.py")
    result = calibrate(args.directory)
    receipt = json.dumps(result, indent=2) + "\n"
    if args.output:
        args.output.write_text(receipt)
    print(receipt, end="")
    return 0 if all(row["status"] == "correct" for row in result["cases"]) else 1


if __name__ == "__main__":
    sys.exit(main())
