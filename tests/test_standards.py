"""Regression controls for the repo-owned adapters."""

import json
import csv
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import check
from lines import counts
import observe


class Controls(unittest.TestCase):
    def test_migration_map_has_unique_sources_and_live_targets(self):
        with Path("standards/migration.tsv").open() as stream:
            rows = list(csv.DictReader(stream, delimiter="\t"))
        sources = {
            line.split("  ", 1)[1]
            for line in Path("standards/sources.sha256").read_text().splitlines()
        }
        self.assertEqual(sources, {r["source"] for r in rows})
        self.assertEqual(
            len(rows),
            len({(r["source"], r["section"], r["group"], r["item"]) for r in rows}),
        )
        self.assertEqual(sum(r["section"] == "scorecards" for r in rows), 389)
        self.assertEqual(sum(r["section"] == "rubrics" for r in rows), 62)
        for r in rows:
            self.assertIn(r["disposition"], {"adapted", "retired"})
            self.assertTrue(r["target_or_reason"])
            if r["disposition"] == "adapted":
                for target in r["target_or_reason"].split("+"):
                    self.assertTrue(
                        Path("standards", target + ".yaml").is_file(), target
                    )

    def test_signed_review_requires_the_consumers_key(self):
        contract = "https://seikika.com/evidence/permissions/v1"
        entry = ("permissions", "review", contract)
        # A disposable signer and synthetic observation only exercise the transport.
        payload = json.dumps(
            {
                "predicateType": contract,
                "predicate": {"terms_checked": True, "intended_use_allowed": False},
            }
        )
        with tempfile.TemporaryDirectory() as tmp:
            key = Path(tmp) / "test.key"
            public = observe.run(observe.CLI, "keygen", key).stdout.strip()
            observe.run(
                observe.CLI,
                "measure",
                ".",
                "--name",
                "seikika",
                "--scope",
                "internal/permissions",
                "--save",
                Path(tmp) / "permissions-seikika.json",
                "--sign",
                key,
                "--",
                "printf",
                "%s",
                payload,
            )
            with patch.dict(os.environ, REVIEW_DIR=tmp, REVIEW_KEY=public):
                row = check.assess(None, entry, "seikika", {})
                self.assertEqual(row["status"], "fail")
                os.environ["REVIEW_KEY"] = "00" * 32
                row = check.assess(None, entry, "seikika", {})
                self.assertEqual(row["status"], "unknown")

    def test_missing_coverage_file_is_not_a_smaller_denominator(self):
        with self.assertRaises(ValueError):
            counts({"a", "b"}, {"a": (1, 1)})
        self.assertEqual(
            counts({"a", "b"}, {"a": (1, 1), "b": (3, 1)}),
            {"counted": 4, "uncovered": 2, "percent": 50},
        )

    def test_missing_receipt_never_reuses_a_success(self):
        entry = ("rust-format", "gate", "https://seikika.com/evidence/rust-tools/v1")
        with patch.object(check, "collect", return_value=(None, "tool unavailable")):
            row = check.assess(None, entry, "repo", {})
        self.assertEqual(row["status"], "unknown")

    def test_review_is_independent(self):
        with (
            patch.dict(os.environ, REVIEW_KEY=""),
            patch.object(check, "collect", side_effect=AssertionError),
        ):
            row = check.assess(
                None,
                (
                    "commit-review",
                    "review",
                    "https://seikika.com/evidence/commit-review/v1",
                ),
                "repo",
                {},
            )
        self.assertEqual(row["status"], "unknown")

    def test_multiple_thresholds_share_one_observation(self):
        with tempfile.TemporaryDirectory() as tmp:
            cache = {}
            with patch.object(check, "collect", wraps=check.collect) as measure:
                for slug in ("function-size", "short-functions"):
                    entry = (
                        slug,
                        "report",
                        "https://seikika.com/evidence/rust-source/v1",
                    )
                    row = check.assess(Path(tmp), entry, "seikika-core", cache)
                    self.assertEqual(row["basis"], "evaluated")
                self.assertEqual(measure.call_count, 1)

    def test_unassigned_source_is_visible(self):
        with patch.object(
            observe, "files", return_value=observe.files() + [Path("future.go")]
        ):
            self.assertGreater(observe.repository()["unassigned"], 0)

    def test_scorecard_no_result_is_not_zero(self):
        report = dict(
            scorecard=dict(version="v5.7.0"),
            checks=[dict(name="Packaging", reason="absent", score=-1)],
        )
        with patch.object(observe, "run") as cmd:
            cmd.return_value.stdout = json.dumps(report)
            self.assertNotIn("score", observe.observe("openssf", "Packaging", None))
            report["checks"][0]["score"] = 0
            cmd.return_value.stdout = json.dumps(report)
            self.assertEqual(
                observe.observe("openssf", "Packaging", None), {"score": 0}
            )


if __name__ == "__main__":
    unittest.main()
