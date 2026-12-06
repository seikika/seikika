#!/usr/bin/env python3
"""Run the built CLI's validate, test and derive on the reference portal and compare the outputs.

    python3 scripts/check-reference-cli.py [--seikika BIN]    # mise run check:reference:cli

`seikika test` must pass with authorization tests and results in its report, and `seikika derive`
must reproduce the portal's committed expected outputs byte for byte (AGENTS.md, Implementing).
Exit status: 0 when all of that holds, 1 when it does not, 2 on a usage error.
"""

import argparse
import json
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
PORTAL = "examples/reference-portal"
EXPECTED = [
    "expected/entities.json",
    "expected/scorecards.json",
    "expected/options.json",
    "expected/orphans.json",
    "authz/tuples.expected.json",
]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--seikika", default=str(ROOT / "target/debug/seikika"), metavar="BIN")
    args = parser.parse_args(argv)
    failures = []

    subprocess.run([args.seikika, "validate", PORTAL], cwd=ROOT, check=True)
    tested = subprocess.run([args.seikika, "test", PORTAL, "--format", "json"], cwd=ROOT,
                            capture_output=True, text=True, check=False)
    try:
        report = json.loads(tested.stdout)
    except json.JSONDecodeError:
        sys.stderr.write(tested.stderr)
        failures.append(f"seikika test exited {tested.returncode} without a JSON report")
        report = {}
    if report and (tested.returncode != 0 or not (
            report.get("failed") == 0 and report.get("authz_tests") and report.get("results"))):
        failures.append(f"seikika test exited {tested.returncode}: failed={report.get('failed')}, "
                        f"{len(report.get('authz_tests') or [])} authz tests, {len(report.get('results') or [])} results")

    with tempfile.TemporaryDirectory() as out:
        subprocess.run([args.seikika, "derive", PORTAL, "--out", out], cwd=ROOT, check=True)
        for name in EXPECTED:
            derived, committed = Path(out, name), ROOT / PORTAL / name
            if not derived.is_file() or derived.read_bytes() != committed.read_bytes():
                failures.append(f"{PORTAL}/{name}: seikika derive does not reproduce it")

    for failure in failures:
        print(failure, file=sys.stderr)
    if not failures:
        print(f"{PORTAL}: validate, test and derive agree with its expected outputs")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
