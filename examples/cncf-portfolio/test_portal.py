"""Offline cross-checks of the package, connectors and delivered site."""
import copy
from datetime import date, timedelta
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

from build import HERE, build, compare, project_rows
from urllib.error import HTTPError

from collect import download, history, insights, periods, scorecard
from emit import decide, measure
from golang import inspect_file
from refresh import refresh

DOC = json.loads((HERE / "inputs.json").read_text())
ROW = next(r for r in DOC["projects"] if r["name"] == "OpenFGA")


class Portfolio(unittest.TestCase):
    def test_missing(self):
        r = dict(ROW, sha="", clo=[])
        self.assertEqual(set(decide(measure(r)).values()), {"unknown"})
        r = dict(ROW, contexts=False, protected=1, security=None)
        for field in ("visibleChecks", "protectedBranch", "securityFile"):
            self.assertEqual(decide(measure(r))[field], "unknown")

    def test_member_rules(self):
        a = ["a/b", "1"*40, True, 1, False, "code"]
        b = ["a/c", "2"*40, False, 0, True, "community"]
        r = dict(ROW, clo=[a, b])
        self.assertTrue(measure(r)["membersProtected"])
        b[4] = False
        self.assertFalse(measure(r)["membersProtected"])
        self.assertTrue(measure(r, "code")["membersProtected"])
        b[1] = None
        self.assertNotIn("membersProtected", measure(r))

    def test_external_identity(self):
        self.assertIsNone(insights("not data", "other", "a/b"))
        html = '<script id="__NUXT_DATA__">' + json.dumps([
            dict(slug=1, name=2, repositories=3, archivedRepositories=4), "proj", "Project", [5], [],
            dict(url=6), "https://github.com/a/b"]) + "</script>"
        self.assertIsNone(insights(html, "other", "a/b"))
        self.assertIsNone(insights(html, "proj", "a/c"))
        self.assertEqual(insights(html, "proj", "A/B")["repos"], ["a/b"])
        doc = dict(repo=dict(name="github.com/a/b", commit="1"*40), date="2026-01-01",
                   scorecard=dict(version="v1"), score=0, checks=[dict(name="lint", score=-1)])
        self.assertIsNone(scorecard(doc, "a/c"))
        self.assertIsNone(scorecard(doc, "a/b")["checks"]["lint"])

    def test_go_signals(self):
        self.assertEqual(inspect_file("Makefile", "# go test\n\techo go vet\n\tgo test -race ./..."), {"test", "race"})
        self.assertEqual(inspect_file(".golangci.yml", "version: 2"), {"config"})
        flow = "jobs:\n  ci:\n    steps:\n    - uses: golangci/golangci-lint-action@v7\n    - run: go vet ./..."
        self.assertEqual(inspect_file(".github/workflows/test.yml", flow), {"lint", "vet"})
        self.assertIsNone(inspect_file(".github/workflows/test.yml", "{"))
        go = dict(root="go.mod", version=None, skipped=[], paths={"config": ["file"]})
        scores = decide(measure(dict(ROW, go=go)))
        self.assertEqual((scores["goVersion"], scores["goAnalysis"]), ("fail", "unknown"))

    def test_external_throttle(self):
        error = HTTPError("https://example.org", 429, "rate limited", {}, None)
        with tempfile.TemporaryDirectory() as folder, patch("collect.urlopen", side_effect=error):
            dest = Path(folder) / "missing"
            self.assertFalse(download(error.url, dest))
            self.assertFalse(dest.exists())

    def test_stale_history(self):
        with tempfile.TemporaryDirectory() as folder, patch("collect.subprocess.run") as run:
            cached = Path(folder) / str(ROW["id"])
            cached.write_text(json.dumps(dict(sha=ROW["sha"], end="2025-01-01")))
            run.return_value.stdout = b'{"errors":[{"type":"RATE_LIMITED"}]}'
            with self.assertRaises(RuntimeError):
                history([ROW], date(2026, 1, 1), Path(folder))
            self.assertEqual(json.loads(cached.read_text())["end"], "2025-01-01")

    def test_windows(self):
        days = [date.fromisoformat(a) + timedelta(days=i) for a, b in periods(date(2024, 5, 1))
                for i in range((date.fromisoformat(b) - date.fromisoformat(a)).days + 1)]
        self.assertEqual(len(set(days)), 360)
        self.assertEqual(days[-1], date(2024, 4, 30))

    def test_identity(self):
        current = dict(observed="2025-03-01", projects=[dict(ROW)])
        prior = dict(observed="2025-01-01", projects=[dict(ROW, clo=[], protected=False)])
        compare(current, prior)
        self.assertFalse(current["projects"][0]["prior"]["sameMembers"])
        self.assertEqual(current["projects"][0]["prior"]["results"]["protected"], "fail")
        with self.assertRaises(ValueError):
            compare(prior, current)
        with patch("refresh.observe", return_value={"id": -1}), self.assertRaises(ValueError):
            list(refresh([ROW]))

    def test_end_to_end(self):
        with tempfile.TemporaryDirectory() as temp:
            out = Path(temp)
            build(out)
            with ZipFile(out / "practice-kit.zip") as kit:
                self.assertIn("reference.py", kit.namelist())
                self.assertIn(".seikika/seikika.yaml", kit.namelist())
            native = json.loads((out / "report/report.json").read_text())
            rows = list(project_rows(DOC, native))
            self.assertEqual(len(rows), len(DOC["projects"]))
            bad = copy.deepcopy(native)
            bad["scores"]["protected"]["census-project:" + rows[0]["key"]] = {"level": "skipped"}
            with self.assertRaises(ValueError):
                list(project_rows(DOC, bad))


if __name__ == "__main__":
    unittest.main()
