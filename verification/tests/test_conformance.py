"""A matching verdict alone cannot certify an engine or a replay."""
import json
import subprocess
import unittest

from conformance import validate
from check import PROFILE, PINS, internal_cases, require_cases, require_report


class Conformance(unittest.TestCase):
    def test_incomplete_or_substituted(self):
        cases = internal_cases()
        require_cases("internal", cases)
        for changed in (cases[:1], cases[:-1] + cases[:1], list(reversed(cases))):
            with self.assertRaisesRegex(ValueError, "unreviewed internal"):
                require_cases("internal", changed)

    def test_coverage_independent_of_report(self):
        for name, (n, digest) in PINS.items():
            report = dict(profile=PROFILE, structured=True, count=n, corpus_sha256=digest, differences=[])
            require_report(name, report)
            for mutation in (dict(count=1), dict(corpus_sha256="0" * 64), dict(differences=[{}]),
                             dict(profile="old"), dict(structured=False)):
                with self.assertRaises(ValueError):
                    require_report(name, {**report, **mutation})

    def test_exit_three_with_success_report(self):
        case = dict(name="invalid", expected="invalid-clause")
        validate(case, subprocess.CompletedProcess([], 3, "", "error: missing field"))
        with self.assertRaises(AssertionError):
            validate(case, subprocess.CompletedProcess([], 3, '{"status": "pass"}', ""))

    def test_same_unknown_wrong_basis_or_exit(self):
        case = dict(name="gap", expected="unknown")
        row = dict(status="unknown", basis="missing_facts")
        result = dict(profile=PROFILE, status="unknown", rows=[row])

        def check(code, data):
            validate(case, subprocess.CompletedProcess([], code, json.dumps(data)))

        check(2, result)
        for code, changes in [(0, {}), (2, {"profile": "wrong"}), (2, {"status": "pass"}),
                              (2, {"rows": [dict(row, basis="subject_mismatch")]}),
                              (2, {"rows": [dict(row, status="pass")]})]:
            with self.assertRaises(AssertionError):
                check(code, {**result, **changes})


if __name__ == "__main__":
    unittest.main()
