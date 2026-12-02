#!/usr/bin/env python3
"""Run coverage.py on the infrastructure collector and emit one package record.

coverage.py still reports on its own (`coverage run`, `coverage report`).
This script is the fitting that sums its LCOV onto the infrastructure
standards package. The pin is coverage 7.18.0 in `.seikika/standards/coverage.yaml`.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from line_coverage import coverage_records, python_source

PIN = "7.18.0"
ROOT = Path(__file__).resolve().parents[1]


def main() -> int:
    os.chdir(ROOT)
    probe = subprocess.run(
        [sys.executable, "-m", "coverage", "--version"],
        capture_output=True,
        text=True,
    )
    version = (probe.stdout + probe.stderr).strip()
    if probe.returncode != 0 or PIN not in version:
        print(
            f"coverage.py {PIN} is required (tools: coverage in "
            f".seikika/standards/coverage.yaml); got {version or 'not installed'}",
            file=sys.stderr,
        )
        return 1
    with tempfile.TemporaryDirectory(prefix="seikika-py-cov-") as tmp:
        data = Path(tmp) / ".coverage"
        lcov = Path(tmp) / "coverage.lcov"
        run = subprocess.run(
            [
                sys.executable, "-m", "coverage", "run",
                "--data-file", str(data),
                "--include", "packages/infrastructure/collect.py",
                "packages/infrastructure/tests/test_collector.py",
            ],
            capture_output=True,
            text=True,
        )
        if run.returncode != 0:
            sys.stderr.write(run.stdout)
            sys.stderr.write(run.stderr)
            return run.returncode
        exported = subprocess.run(
            [
                sys.executable, "-m", "coverage", "lcov",
                "--data-file", str(data),
                "-o", str(lcov),
            ],
            capture_output=True,
            text=True,
        )
        if exported.returncode != 0:
            sys.stderr.write(exported.stdout)
            sys.stderr.write(exported.stderr)
            return exported.returncode or 1
        records = coverage_records(
            lcov.read_text(),
            tool="coverage",
            root=str(ROOT),
            keep=python_source,
            package={
                "name": "infrastructure",
                "path": "packages/infrastructure/seikika-package.yaml",
            },
        )
    if not records:
        print("coverage.py reported no infrastructure sources", file=sys.stderr)
        return 1
    for record in records:
        print(json.dumps({
            "type": "record",
            "kind": "package-coverage",
            "externalId": f"standard-package:{record['path']}",
            "data": record,
        }))
    return 0


if __name__ == "__main__":
    sys.exit(main())
