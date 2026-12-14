"""Exercise the real verifier with synthetic local receipts, never a live database."""

from datetime import date, timedelta
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from check import observing
from collect import ROOT, TOPICS, review
from database import Mismatch, expect
from workload import p95
import yaml


class PostgresReview(unittest.TestCase):
    def test_interruption_and_contradiction(self):
        results = {"facts": {}}
        with self.assertRaises(TimeoutError), observing(results, "upgrade", "round_trip"):
            raise TimeoutError("lost test host")
        self.assertEqual(results["facts"], {})
        with self.assertRaises(Mismatch), observing(results, "upgrade", "round_trip"):
            expect(False, "old client allowed the restricted operation")
        self.assertEqual(results["facts"], {"upgrade": {"round_trip": False}})

    def test_nearest_rank(self):
        self.assertEqual(p95(list(range(20, 0, -1))), 19)
        self.assertEqual(p95([1, 3, 2]), 3)

    def test_projection(self):
        revision = "a" * 40
        with tempfile.TemporaryDirectory() as folder:
            base = Path(folder)
            subject = base / "revision"
            subject.write_text(revision + "\n")
            ledger = base / "history.json"
            rows = []
            for topic in TOPICS:
                slug = "postgres-" + topic
                clause = ROOT / f"standards/{slug}.yaml"
                guide = yaml.safe_load((ROOT / f"standards/{slug}.guide.yaml").read_bytes())
                for case in guide["examples"]:
                    result = case["expect"]
                    payload = {"predicateType": yaml.safe_load(clause.read_bytes())["evidence"],
                               "predicate": case["facts"]}
                    receipt = base / f"{slug}-{len(rows)}.json"
                    subprocess.run([
                        "seikika-verify", "measure", subject, "--profile", ROOT / guide["contract"],
                        "--save", receipt, "--", sys.executable, "-c",
                        "import sys; print(sys.argv[1])", json.dumps(payload),
                    ], check=True, capture_output=True)
                    rows.append(dict(slug=slug, date=date.today().isoformat(), subject=subject.name,
                                     receipt=receipt.name, edition=sha256(clause.read_bytes()).hexdigest(),
                                     outcome=result))

            def observed(selection):
                ledger.write_text(json.dumps([{k: v for k, v in r.items() if k != "outcome"} for r in selection]))
                return review(revision, ledger)["data"]

            empty = {"revision": revision}
            passed = [row for row in rows if row["outcome"] == "pass"]
            good = empty | dict.fromkeys(TOPICS, True)
            self.assertEqual(observed(passed), good)
            pending = base / (revision + ".pending")
            pending.touch()
            self.assertEqual(review(revision, ledger)["data"], empty)
            pending.unlink()
            self.assertEqual(review("b" * 40, ledger)["data"], {"revision": "b" * 40})
            self.assertEqual(observed([r for r in rows if r["outcome"] == "unknown"]), empty)
            self.assertEqual(observed([passed[0] | {"edition": "0" * 64}]), empty)
            tomorrow = (date.today() + timedelta(days=1)).isoformat()
            self.assertEqual(observed([passed[0] | {"date": tomorrow}]), empty)
            failures = [r for r in rows if r["outcome"] == "fail"]
            bad = empty | dict.fromkeys(TOPICS, False)
            self.assertEqual(observed(failures + passed), bad)
            self.assertEqual(observed(passed + failures), bad)
            pending.touch()
            self.assertEqual(observed(passed + failures), bad)


if __name__ == "__main__":
    unittest.main()
