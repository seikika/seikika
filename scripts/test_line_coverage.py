#!/usr/bin/env python3
"""Parser tests for the Rust and Python line-coverage fittings."""

import unittest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from line_coverage import coverage_records, python_source, rust_source


ROOT = "/repo"


class LineCoverageTest(unittest.TestCase):
    def test_llvm_lcov_becomes_one_record_for_the_crate(self):
        lcov = "\n".join([
            "SF:/repo/crates/seikika-secrets/src/b64.rs",
            "DA:1,1",
            "DA:2,4",
            "end_of_record",
            "SF:/repo/crates/seikika-secrets/src/backends/file.rs",
            "DA:10,1",
            "DA:12,0",
            "DA:13,0",
            "DA:14,0",
            "DA:16,2",
            "end_of_record",
            "SF:/repo/target/debug/build/serde-abc/out/private.rs",
            "DA:1,0",
            "end_of_record",
            "SF:/usr/lib/rustlib/src/rust/library/core/src/lib.rs",
            "DA:1,1",
            "end_of_record",
        ])
        records = coverage_records(
            lcov,
            tool="llvm-cov",
            root=ROOT,
            keep=rust_source,
            package={
                "name": "seikika-secrets",
                "path": "crates/seikika-secrets",
            },
        )
        self.assertEqual(records, [{
            "name": "seikika-secrets",
            "path": "crates/seikika-secrets",
            "tool": "llvm-cov",
            "linePercent": 57,
            "uncoveredLines": [
                "crates/seikika-secrets/src/backends/file.rs:12-14",
            ],
            "uncoveredLineCount": 3,
        }])

    def test_coverage_py_lcov_becomes_one_record_for_the_package(self):
        lcov = "\n".join([
            "SF:/repo/packages/infrastructure/collect.py",
            "DA:22,1",
            "DA:23,0",
            "end_of_record",
            "SF:/repo/packages/infrastructure/tests/test_collector.py",
            "DA:1,1",
            "end_of_record",
            "SF:scripts/not_measured.py",
            "DA:1,0",
            "end_of_record",
        ])
        records = coverage_records(
            lcov,
            tool="coverage",
            root=ROOT,
            keep=python_source,
            package={
                "name": "infrastructure",
                "path": "packages/infrastructure/seikika-package.yaml",
            },
        )
        self.assertEqual(records, [{
            "name": "infrastructure",
            "path": "packages/infrastructure/seikika-package.yaml",
            "tool": "coverage",
            "linePercent": 50,
            "uncoveredLines": ["packages/infrastructure/collect.py:23"],
            "uncoveredLineCount": 1,
        }])

    def test_python_job_calls_the_coverage_cli(self):
        from py_coverage import coverage_argv

        # pipx (pages CI) and pip install the console script. python -m coverage
        # only sees a module in that interpreter, so a pipx install reports
        # "No module named coverage".
        self.assertEqual(coverage_argv(), ["coverage"])


if __name__ == "__main__":
    unittest.main()
