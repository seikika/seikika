"""Exercise full publication boundaries with a copied portal and durable SQLite."""

from copy import deepcopy
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

from fixtures import ROOT, inputs
from cloudflare_live import REFRESH as R
from test_cloudflare import capture, pair


class Refresh(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.state = self.root / "state"
        self.plans = {}
        self.snapshots = {}
        for name, (scope, data, owners) in inputs().items():
            self.plans[name] = dict(
                provider=name,
                scopes={scope: dict(minimum=dict.fromkeys(data, 0), owners=owners)},
            )
            self.snapshots[name] = dict(provider=name, scopes={scope: data})
        self.plans["cloudflare"], self.snapshots["cloudflare"] = pair(capture())

    def collect(self, module, plan):
        return deepcopy(dict(self.snapshots[module["PROVIDER"]], observed=time.time()))

    def run_cli(self, *args):
        plans = []
        for name, plan in self.plans.items():
            p = self.root / (name + ".json")
            p.write_text(json.dumps(plan))
            plans.extend(["--plan", str(p)])
        proc = subprocess.run(
            [
                sys.executable,
                "-B",
                ROOT / "integrations/cloud/refresh.py",
                *args,
                "--state",
                self.state,
                *plans,
            ],
            cwd=self.root,
            text=True,
            capture_output=True,
            timeout=30,
        )
        self.assertNotIn("123456789012", proc.stdout + proc.stderr)
        self.assertFalse(proc.stderr)
        return proc.returncode, json.loads(proc.stdout)

    def test_restart_export_outage_and_recovery(self):
        path = self.root / "report.json"
        with R["store"](self.state) as db:
            first = R["publish"](db, self.plans, self.collect)
            self.assertEqual(first["scopes"], 5)
            before = R["latest"](db)
        self.assertEqual(self.run_cli("health")[0], 1)
        self.assertEqual(self.run_cli("export", "--out", path)[0], 1)
        self.assertEqual(json.loads(path.read_bytes()), before[1]["report"])
        self.assertEqual(path.stat().st_mode & 0o077, 0)
        self.assertEqual(self.run_cli("export", "--out", path)[0], 2)

        def fail_last(module, plan):
            if module["PROVIDER"] == "cloudflare":
                raise OSError("secret")
            return self.collect(module, plan)

        with R["store"](self.state) as db:
            with self.assertRaises(OSError):
                R["publish"](db, self.plans, fail_last)
            self.assertEqual(R["latest"](db), before)
        self.assertEqual(self.run_cli("health")[0], 2)
        with R["store"](self.state) as db:
            self.assertEqual(R["publish"](db, self.plans, self.collect)["added"], 0)
            self.assertEqual(R["health"](db, self.plans)["status"], "fresh")

    def test_interruption_and_database_failure(self):
        with R["store"](self.state) as db:
            R["publish"](db, self.plans, self.collect)
            original = R["latest"](db)

            def interrupt(*args):
                raise KeyboardInterrupt()

            with self.assertRaises(KeyboardInterrupt):
                R["publish"](db, self.plans, interrupt)
            with self.assertRaises(ValueError):
                R["health"](db, self.plans)
            db.execute(
                "CREATE TRIGGER stop BEFORE UPDATE OF status ON attempts WHEN NEW.status='published' BEGIN SELECT RAISE(ABORT,'simulation'); END"
            )
            with self.assertRaises(sqlite3.IntegrityError):
                R["publish"](db, self.plans, self.collect)
            self.assertEqual(original, R["latest"](db))
            db.execute("DROP TRIGGER stop")
            R["publish"](db, self.plans, self.collect)
            with (
                patch("time.time", return_value=time.time() + 901),
                self.assertRaises(ValueError),
            ):
                R["health"](db, self.plans)
            with self.assertRaises(ValueError):
                R["publish"](
                    db,
                    self.plans,
                    lambda m, p: dict(self.collect(m, p), observed=time.time() - 15),
                )

    def test_substitution_cannot_reuse_approval(self):
        def run(approve=None):
            with R["store"](self.state) as db:
                return R["publish"](db, self.plans, self.collect, approve)

        run()
        self.snapshots["aws"]["scopes"]["123456789012"]["Buckets"].clear()
        held = run()
        self.assertEqual(held["status"], "held")
        path = self.root / "changes.json"
        self.assertEqual(self.run_cli("review", "--out", path)[0], 2)
        self.assertEqual(json.loads(path.read_bytes())["review"], held["review"])
        self.snapshots["gcp"]["scopes"]["123"]["buckets"].clear()
        again = run(held["review"])
        self.assertEqual(again["status"], "held")
        self.assertNotEqual(held["review"], again["review"])
        self.assertEqual(run(again["review"])["status"], "published")
        self.assertEqual(run()["removed"], 0)
        self.plans.pop("aws")
        with self.assertRaises(ValueError):
            run()

    def test_concurrency_permissions_and_bad_plan(self):
        with R["store"](self.state):
            self.assertEqual(self.run_cli("health")[0], 2)
            with self.assertRaises(BlockingIOError), R["store"](self.state):
                self.fail("second writer")
        self.state.chmod(0o755)
        with self.assertRaises(ValueError), R["store"](self.state):
            self.fail("shared directory")
        self.state.chmod(0o700)
        link = self.root / "other"
        link.symlink_to(self.state)
        with self.assertRaises(ValueError), R["store"](link):
            self.fail("symlink")
        with self.assertRaises(ValueError):
            R["adapter"]("../other")

    def test_failed_attempts_are_bounded(self):
        with R["store"](self.state) as db:
            with db:
                db.executemany(
                    "INSERT INTO attempts(started,status) VALUES(0,?)",
                    [("running",)] * 100,
                )
            with self.assertRaises(RuntimeError):
                R["publish"](db, self.plans, lambda *_: self.fail_collection())
            self.assertEqual(
                db.execute("SELECT count(*) FROM attempts").fetchone(), (100,)
            )

    def fail_collection(self):
        raise RuntimeError("unavailable")

    def test_backup_history_and_recovery(self):
        import runpy

        with patch.object(sys, "path", [str(ROOT / "integrations/cloud"), *sys.path]):
            version = runpy.run_path(str(ROOT / "integrations/cloud/graph.py"))[
                "version"
            ]
        with R["store"](self.state) as db:
            first = R["publish"](db, self.plans, self.collect)
            before = version(db)
            path = self.root / "backup.json"
            checksum = R["backup"](db, self.plans, path)["checksum"]
            self.snapshots["aws"]["scopes"]["123456789012"]["Buckets"].clear()
            held = R["publish"](db, self.plans, self.collect)
            self.assertEqual(R["metrics"](db, self.plans)["status"], "unknown")
            changed = R["publish"](db, self.plans, self.collect, held["review"])
            self.assertEqual(version(db, first["attempt"]), before)
            self.assertGreater(changed["removed"], 0)
            self.assertNotEqual(version(db)[1], before[1])
            with self.assertRaises(ValueError):
                version(db, held["attempt"])
            with self.assertRaises(ValueError):
                R["restore"](db, self.plans, path, checksum)
        with R["store"](self.root / "restored") as db:
            with self.assertRaises(ValueError):
                R["restore"](db, self.plans, path, "bad")
            R["restore"](db, self.plans, path, checksum)
            self.assertEqual(before, version(db))

    def test_conflicting_report(self):
        source = {
            name: self.collect(R["adapter"](name), plan)
            for name, plan in self.plans.items()
        }
        report = R["report"](self.plans, source)
        uid = next(iter(report["scores"]["cloudflare-observability"]))
        report["results"]["cloudflare-observability"][uid]["level"] = "none"
        with (
            patch.dict(R["evaluate"].__globals__, report=lambda *_: report),
            self.assertRaises(ValueError),
        ):
            R["evaluate"](self.plans, source)
        with (
            patch.dict(os.environ, CLOUDFLARE_API_TOKEN="sentinel"),
            patch("subprocess.run") as process,
        ):
            process.return_value.returncode = 1
            with self.assertRaises(ValueError):
                R["report"](self.plans, source)
            self.assertNotIn("CLOUDFLARE_API_TOKEN", process.call_args.kwargs["env"])


class Graph(unittest.TestCase):
    def test_shortest_paths_are_bounded_and_explicit(self):
        import runpy
        import sys

        with patch.object(sys, "path", [str(ROOT / "integrations/cloud"), *sys.path]):
            paths = runpy.run_path(str(ROOT / "integrations/cloud/graph.py"))["paths"]
        args = (
            {"a", "b", "c", "d"},
            [
                json.dumps(e)
                for e in (["a", "uses", "b"], ["b", "uses", "a"], ["b", "uses", "c"])
            ],
        )
        self.assertEqual(set(paths(*args, "a", depth=1)), {"b"})
        self.assertEqual(
            set(paths(*args, "d", reverse=True, joins=[["c", "d"]])), {"a", "b", "c"}
        )
        self.assertEqual(paths(*args, "d", reverse=True), {})
        for opts in (dict(depth=0), dict(limit=1), dict(joins=[["a", "e"]])):
            with self.assertRaises(ValueError):
                paths(*args, "a", **opts)
