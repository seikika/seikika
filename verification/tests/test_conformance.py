"""A matching verdict alone cannot certify an engine or a replay."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from conformance import validate
import score
from check import PROFILE, PINS, internal_cases, require_cases, require_report


class Conformance(unittest.TestCase):
    def test_names_and_statements_cannot_approve_another_model(self):
        # A narrower History.dispatched can still satisfy the reviewed theorem.
        with patch.object(score, "APPROVED", score.sha256(b"claims[]").hexdigest()):
            score.require_proofs(b"claims", [], score.APPROVED_MODEL)
            with self.assertRaisesRegex(ValueError, "definitions"):
                score.require_proofs(b"claims", [], "0" * 64)

    def test_rollback_requires_its_reviewed_theorems(self):
        operations = score.inventory()
        checked = {claim for row in operations.values() for claim in row["claims"]}
        score.require_bindings(operations, checked)
        rollback = operations["rollback"]
        for change in (dict(claims=["Clause.disjoint"]), dict(claims=rollback["claims"][:-1]),
                       dict(implementation=operations["compare"]["implementation"]),
                       dict(behavior="Always succeeds.")):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "bindings"):
                score.require_bindings({**operations, "rollback": {**rollback, **change}}, checked)
        with self.assertRaisesRegex(ValueError, "rollback lacks"):
            score.require_bindings(operations, checked - {"History.recovery"})

    def test_correspondence_requires_every_table_and_every_row(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(score, "ROOT", Path(folder)):
            for directory in ("verification/tests", "examples/action-playground", "crates/seikika-org/src/peers"):
                (Path(folder) / directory).mkdir(parents=True)
            tables = dict(rollup=[[[], "unknown"]], rollback=[[["submit"], "pending"]],
                          federation=[[[], ["a"]]], peers=[[[1, 2], [2, False]]])
            score.correspondence(tables, write=True)
            score.correspondence(tables)
            with self.assertRaisesRegex(ValueError, "inventory"):
                score.correspondence({"rollup": tables["rollup"]})
            for name in tables:
                with self.assertRaisesRegex(ValueError, name):
                    score.correspondence({**tables, name: []})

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

    def test_gate_rejects_truncated_replay_without_rerunning_it(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, OPENCLAUSE_REPLAY_DIR=tmp):
            for name, (n, digest) in PINS.items():
                result = dict(profile=PROFILE, structured=True, count=n, corpus_sha256=digest, differences=[])
                (Path(tmp) / f"{name}.json").write_text(json.dumps(result))
            with (patch.object(score, "record") as record,
                  patch.object(score, "compare") as reader,
                  patch.object(score, "replay") as replay):
                score.replays()
                self.assertEqual(record.call_count, 2)
                reader.assert_not_called()
                replay.assert_not_called()
                internal = Path(tmp) / "internal.json"
                internal.write_text(json.dumps(dict(json.loads(internal.read_bytes()), count=1)))
                with self.assertRaisesRegex(ValueError, "unreviewed internal"):
                    score.replays()
                internal.unlink()
                with self.assertRaises(FileNotFoundError):
                    score.replays()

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
