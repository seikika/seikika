"""Regression tests for the internal inventory. Run from the checkout root."""

import copy
import json
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("internal-obligations.py")
audit = runpy.run_path(str(SCRIPT))


def record(kind, name, **data):
    return dict(kind=kind, data=dict(name=name, **data))


class Inventory(unittest.TestCase):
    def setUp(self):
        self.report = dict(format="seikika-report/v1", portal="seikika", fixtures=False,
                           sourceRevision="revision", skippedConnectors=["runner"], campaigns={},
                           scores={"meta-rule": {
                               "rule:repo/docs/test": dict(level="none", rules={"test": "fail"}),
                               "rule:seikika/docs/test": dict(level="none", rules={"test": "unknown"}),
                               "rule:repo/skip": dict(level="skipped"),
                               "rule:seikika/except": dict(level="gold", rules={"test": "waived"}),
                               "rule:seikika/good": dict(level="gold", rules={"test": "pass"}),
                           }})
        self.check = dict(invalid={}, rubrics={"quality": [
            dict(entity="scorecard:seikika/docs", state="stale", verdict="pass"),
            dict(entity="scorecard:seikika/meta-rule", state="fresh", packageReview="pkg", verdict="fail"),
            dict(entity="scorecard:repo/docs", state="missing"),
        ]})
        self.description = [
            record("portal", "seikika", owner="team"),
            record("scorecard", "meta-rule", owner="team"),
            record("rule", "test", scorecard="meta-rule", definition={"fix": "Run it"}),
            record("rubric", "quality", criteria=["works"], refreshVerdicts=1,
                   assessments=1, packageAssessments=1),
        ]

    def collect(self):
        return audit["inventory"](self.report, self.check, self.description)

    def test_external_and_stale_are_never_counted_as_success(self):
        data = self.collect()
        summary = data["summary"]
        self.assertEqual(summary["freshVerdicts"], {"fail": 1})
        self.assertEqual(summary["reviewSources"], {"package": 1, "local": 1, "missing": 1})
        self.assertEqual(summary["exampleReviews"], 1)
        self.assertEqual(summary["outcomes"], {"pass": 1, "unknown": 1, "waived": 1, "fail": 1})
        self.assertEqual(summary["skippedAssignments"], 1)
        self.assertEqual(summary["actions"], {"repair example": 1, "collect evidence": 1, "monitor exception": 1})
        self.assertEqual(summary["missingVerdicts"], 1)
        self.assertEqual(audit["scope"]("finding:quality/scorecard:acme/doc#works"), "example")

    def test_reject_partial_or_conflicting_inputs(self):
        for target, key, value in [
            (self.check, "invalid", {"file": "bad quote"}),
            (self.report, "fixtures", True),
            (self.report, "scores", {}),
            (self.description[-1]["data"], "packageAssessments", 0),
            (self.check["rubrics"], "quality", self.check["rubrics"]["quality"] * 2),
            (self.report["scores"]["meta-rule"]["rule:seikika/good"]["rules"], "test", "unexpected"),
        ]:
            old = target[key]
            target[key] = value
            with self.assertRaises(ValueError):
                self.collect()
            target[key] = old

    def test_cli_preserves_disappearing_findings(self):
        with tempfile.TemporaryDirectory() as directory:
            report, check, desc, out, prior = [Path(directory, p) for p in ("report", "check", "desc", "out", "prior")]
            report.write_text(json.dumps(self.report))
            check.write_text(json.dumps(self.check))
            desc.write_text("\n".join(map(json.dumps, self.description)))
            old = copy.deepcopy(self.collect())
            old["reviews"][1]["origin"] = "local"
            old["reviews"].append(dict(rubric="quality", entity="gone", state="fresh", origin="local", verdict="fail"))
            prior.write_text(json.dumps(old))
            summary = json.loads(subprocess.check_output(
                [sys.executable, SCRIPT, report, check, desc, out, "--previous", prior]))
            data = json.loads(out.read_text())
            self.assertEqual(data["summary"], summary)
            self.assertEqual(len(summary["inputs"]), 3)
            self.assertEqual([c["after"][0] for c in data["comparison"]["changes"]], ["absent", "package"])


if __name__ == "__main__":
    unittest.main()
