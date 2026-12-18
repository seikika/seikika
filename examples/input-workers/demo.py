"""Exercise one-shot SQL collection, preview and offline consumption."""

import hashlib
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import time
import unittest
from contextlib import closing
from pathlib import Path

PORTAL = """
apiVersion: seikika.com/v1alpha1
portal: {name: org, owner: group:owners, seikika: "0.1"}
connectors:
  - {name: inventory, package: inventory, runtime: remote, records: [project]}
kinds:
  - name: Project
    identityFrom: [connector:inventory]
    fields: {tier: {type: integer}}
    sources: {default: [connector:inventory]}
    map:
      - from: inventory/project
        id: "'project:' + record.name"
        set: "{'tier': record.tier}"
scorecards:
  - name: quality
    kind: Project
    owner: group:owners
    levels: [gold]
    rules:
      - {name: critical, level: gold, check: "entity.tier == 1", fix: "Check tier."}
"""

STATE = "sql:inventory-17"
ROSTER = {"project": ["project:api", "project:web"]}
SOURCE = {"component": ".", "connector": "inventory"}
PROCEDURE = "project-tiers-v1"


class Inventory(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.db = self.root / "inventory.sqlite"
        self.command = [
            sys.executable,
            "-I",
            str(Path(__file__).resolve().with_name("worker.py")),
            str(self.db),
        ]
        self.captured = int(time.time()) - 5
        self.measured = time.strftime(
            "%Y-%m-%dT%H:%M:%SZ", time.gmtime(self.captured - 20)
        )
        with closing(sqlite3.connect(self.db)) as db, db:
            db.execute("CREATE TABLE snapshot(state TEXT, captured INTEGER)")
            db.execute("INSERT INTO snapshot VALUES (?, ?)", (STATE, self.captured))
            db.execute(
                "CREATE TABLE inventory(name TEXT PRIMARY KEY, tier INTEGER, measured TEXT)"
            )
            db.executemany(
                "INSERT INTO inventory VALUES (?, ?, ?)",
                [("api", 1, self.measured), ("web", 2, self.measured)],
            )

    def test_worker(self):
        """Run the standalone adapter independently of the CLI."""
        job = {
            "format": "seikika.input-job/1",
            "issuer": "warehouse",
            "portal": "org",
            "procedure": PROCEDURE,
            "state": STATE,
            "expected": ROSTER,
            "attempt": "a" * 64,
            "task": "b" * 64,
            **SOURCE,
        }

        def request(**changes):
            return subprocess.run(
                self.command,
                input=json.dumps(job | changes).encode() + b"\n",
                capture_output=True,
                timeout=5,
            )

        result = request()
        self.assertEqual(result.returncode, 0, result.stderr)
        reply = json.loads(result.stdout)
        self.assertEqual(reply["job"], job)
        self.assertEqual(reply["observed"], self.captured)
        self.assertEqual(reply["records"][0]["observed_at"], self.measured)
        self.assertEqual([r["data"]["tier"] for r in reply["records"]], [1, 2])
        reordered = request(expected={"project": ["project:web", "project:api"]})
        self.assertEqual(reordered.returncode, 0, reordered.stderr)
        for invalid in [
            {"issuer": "other"},
            {"procedure": "unapproved-v2"},
            {"attempt": ""},
            {"state": "sql:newer"},
            {"component": "./other"},
            {"command": ["other"]},
            {"expected": {"project": ["project:api"]}},
        ]:
            rejected = request(**invalid)
            self.assertNotEqual(rejected.returncode, 0)
            self.assertEqual(rejected.stdout, b"")

    def report(self, *args):
        result = subprocess.run(
            [
                "seikika",
                "report",
                ".",
                "-o",
                "json",
                "--input-state",
                STATE,
                "--skip",
                "seikika,seikika-assessments",
                *args,
            ],
            cwd=self.root,
            env={**os.environ, "SEIKIKA_CONNECTORS_DIR": str(self.root / "none")},
            capture_output=True,
            timeout=30,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def configure(self):
        binding = {
            **SOURCE,
            "issuer": "warehouse",
            "command": self.command,
            "timeoutSeconds": 10,
        }
        workers = {"format": "seikika.workers/1", "bindings": [binding]}
        source = {
            **SOURCE,
            "procedure": PROCEDURE,
            "expected": ROSTER,
            "maxAgeSeconds": 3600,
        }
        plan = {"format": "seikika.inputs/1", "policy": "live", "sources": [source]}
        (self.root / "seikika.yaml").write_text(PORTAL)
        (self.root / "workers.json").write_text(json.dumps(workers))
        (self.root / "plan.json").write_text(json.dumps(plan))
        return ["--input-plan", "plan.json", "--input-workers", "workers.json"]

    def test_report(self):
        """Preview without the database, execute once, then replay offline."""
        args = self.configure()
        offline = self.db.rename(self.root / "offline")
        self.report(*args, "--plan-inputs")
        offline.rename(self.db)
        live = self.report(
            *args,
            "--export-dataset",
            "export",
            "--dataset-issuer",
            "ci",
            "--dataset-scope",
            "org",
            "--dataset-id",
            "inventory-17",
        )
        scores = live["scores"]["quality"]
        self.assertEqual(scores["project:api"]["level"], "gold")
        self.assertNotEqual(scores["project:web"]["level"], "gold")

        self.db.unlink()
        (self.root / "workers.json").unlink()
        (self.root / "plan.json").unlink()
        # This test controls both ends of a private temporary directory.
        # In production, authenticate the expected pin independently.
        raw = (self.root / "export" / "dataset.json").read_bytes()
        self.assertEqual(json.loads(raw)["createdAt"], self.captured - 20)
        replay = self.report(
            "--dataset",
            "export",
            "--inputs-sha256",
            hashlib.sha256(raw).hexdigest(),
            "--max-input-age",
            "3600",
        )
        self.assertEqual(live["scores"], replay["scores"])


if __name__ == "__main__":
    unittest.main()
