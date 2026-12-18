"""Run isolated SQL input lessons with the source CLI and the example worker."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
from contextlib import closing
from unittest.mock import patch

import demo
import worker

SCRIPT = str(Path(__file__).resolve())
EXPORT = [
    "--export-dataset",
    "export",
    "--dataset-issuer",
    "ci",
    "--dataset-scope",
    "org",
    "--dataset-id",
    "example",
]
BILLING = "./billing"


def measure(component, database, trace):
    """Count actual SQLite inventory reads in this one worker process."""
    with trace.with_suffix(".starts").open("a", encoding="utf-8") as log:
        print(component, file=log)
    connect = sqlite3.connect

    def record(statement):
        if "from inventory" in statement.lower():
            with trace.open("a", encoding="utf-8") as log:
                print(component, file=log)

    def instrument(*args, **kwargs):
        db = connect(*args, **kwargs)
        db.set_trace_callback(record)
        return db

    # Only the controller command line can bind a worker to a component.
    worker.GRANT["component"] = component
    sys.argv = ["worker.py", database]
    with patch.object(sqlite3, "connect", instrument):
        worker.main()


def relay(mode, database, trace):
    """Model a scheduler hop using a second local process with no network."""
    result = subprocess.run(
        [sys.executable, "-B", SCRIPT, "--measure", ".", database, trace],
        stdin=sys.stdin.buffer,
        capture_output=True,
        check=True,
        timeout=8,
    )
    reply = json.loads(result.stdout)
    if mode == "wrong":
        reply["job"]["attempt"] = "another-attempt"
    print(json.dumps(reply))


def save(path, data):
    path.write_text(json.dumps(data), encoding="utf-8")


def load(path):
    return json.loads(path.read_bytes())


def set_tier(database, tier, state):
    with closing(sqlite3.connect(database)) as db, db:
        db.execute("UPDATE snapshot SET state = ?", (state,))
        db.execute("UPDATE inventory SET tier = ? WHERE name = 'api'", (tier,))


class Lab(demo.Inventory):
    """Reuse the two-project fixture in demo.py, including its cleanup."""

    def setUp(self):
        super().setUp()
        self.plan_args = self.configure()
        self.plan = load(self.root / "plan.json")
        self.workers = load(self.root / "workers.json")
        self.trace = self.root / "reads"
        self.trace.touch()
        self.starts = self.trace.with_suffix(".starts")
        self.starts.touch()
        self.workers["bindings"][0]["command"] = self.command_for(".", self.db)
        (self.root / "cache").mkdir()
        self.state = demo.STATE

    def command_for(self, component, database):
        return [
            sys.executable,
            "-B",
            SCRIPT,
            "--measure",
            component,
            str(database),
            str(self.trace),
        ]

    def reads(self):
        return self.trace.read_text(encoding="utf-8").splitlines()

    def dispatches(self):
        return self.starts.read_text(encoding="utf-8").splitlines()

    def report(self, *args, cwd=None, refusal=None):
        result = subprocess.run(
            [
                "seikika",
                "report",
                ".",
                "-o",
                "snapshot" if "--tree" in args else "json",
                "--skip",
                "seikika,seikika-assessments",
                "--input-state",
                self.state,
                *args,
            ],
            cwd=cwd or self.root,
            env={
                "PATH": os.environ["PATH"],
                "SEIKIKA_CONNECTORS_DIR": str(self.root / "none"),
            },
            capture_output=True,
            timeout=30,
        )
        self.assertEqual(result.returncode, 2 if refusal else 0, result.stderr)
        if refusal:
            self.assertIn(refusal, result.stderr.decode())
            self.assertEqual(result.stdout, b"")
            return
        return json.loads(result.stdout)

    def collect(self, *args, policy="live", refusal=None):
        self.plan["policy"] = policy
        save(self.root / "plan.json", self.plan)
        save(self.root / "workers.json", self.workers)
        cache = [] if policy == "live" else ["--input-cache", "cache"]
        return self.report(*self.plan_args, *cache, *args, refusal=refusal)

    def check_scores(self, report, api):
        scores = report["scores"]["quality"]
        self.assertEqual(scores["project:api"]["rules"]["critical"], api)
        self.assertEqual(scores["project:web"]["rules"]["critical"], "fail")
        self.assertEqual(scores["project:api"]["level"] == "gold", api == "pass")
        self.assertNotEqual(scores["project:web"]["level"], "gold")
        return scores

    def local(self):
        self.collect(policy="require-existing", refusal="missing required input")
        print("local: empty cache, require-existing stopped (exit 2)")
        self.preview("run")
        self.assertEqual(self.dispatches(), [])
        self.assertEqual(self.reads(), [])
        first = self.check_scores(self.collect(policy="prefer-existing"), "pass")
        self.preview("reuse")
        second = self.check_scores(self.collect(policy="require-existing"), "pass")
        self.assertEqual(first, second)
        self.assertEqual(self.reads(), ["."])
        print("local: run then reuse, 2 reports, 1 inventory SELECT, identical scores")
        self.plan["sources"][0]["maxAgeSeconds"] = 1
        self.collect(policy="prefer-existing", refusal="expired planned input")
        self.assertEqual(self.dispatches(), ["."])
        self.assertEqual(self.reads(), ["."])
        print("local: rows older than 1 second, stopped without dispatch (exit 2)")

    def preview(self, action):
        result = self.collect("--plan-inputs", policy="prefer-existing")
        (source,) = result["sources"]
        self.assertEqual(source["action"], action)
        self.assertTrue(source["worker"])

    def sql(self, tier, wrong_state, rehearse):
        if tier == 2:
            self.state = "sql:inventory-18"
            set_tier(self.db, tier, self.state)
        if wrong_state or rehearse:
            correct = self.state
            self.state = "sql:unapproved"
            self.collect(refusal="input worker failed")
            self.assertEqual(self.reads(), [])
            print("sql: wrong revision rejected before the inventory SELECT (exit 2)")
            if wrong_state:
                print("Retry without --wrong-state to use the matching revision.")
                raise SystemExit(2)
            self.state = correct
        outcome = "pass" if tier == 1 else "fail"
        self.check_scores(self.collect(), outcome)
        self.assertEqual(self.reads(), ["."])
        print(f"sql: project:api tier {tier} {outcome}, project:web tier 2 fail")

    def replay_args(self):
        # This lab controls producer and consumer. A real reader must obtain
        # the approved digest independently of the storage provider.
        root = (self.root / "export/dataset.json").read_bytes()
        pin = hashlib.sha256(root).hexdigest()
        return ["--inputs-sha256", pin, "--max-input-age", "3600"]

    def ci(self):
        binding = self.workers["bindings"][0]
        command = binding["command"]
        binding["command"] = [str(self.root / "unavailable")]
        self.collect(*EXPORT, refusal="cannot start input worker")
        self.assertFalse((self.root / "export" / "dataset.json").exists())
        self.assertEqual(self.reads(), [])
        binding["command"] = command
        original = self.check_scores(self.collect(*EXPORT), "pass")
        pin = self.replay_args()
        self.db.unlink()
        reader = self.root / "reader"
        reader.mkdir()
        (reader / "seikika.yaml").write_text(demo.PORTAL, encoding="utf-8")
        save(
            reader / "origin.json",
            {"kind": "directory", "path": str(self.root / "export")},
        )
        args = [*pin, "--dataset-origin", "origin.json", "--dataset"]
        replay = self.report(*args, "download", cwd=reader)
        self.assertEqual(original, self.check_scores(replay, "pass"))
        print("ci: second checkout replayed the export without the database")
        (reader / "download" / f"{pin[1]}.json").write_bytes(b"{}")
        self.report(*args, "download", cwd=reader, refusal="dataset digest mismatch")
        repaired = self.report(*args, "fresh", cwd=reader)
        self.assertEqual(original, self.check_scores(repaired, "pass"))
        self.assertEqual(self.reads(), ["."])
        print(
            "ci: corrupt cache rejected (exit 2), fresh cache restored the same scores"
        )

    def remote(self):
        binding = self.workers["bindings"][0]
        inputs = [str(self.db), str(self.trace)]
        relay_cmd = [sys.executable, "-B", SCRIPT, "--relay"]
        binding["command"] = [*relay_cmd, "wrong", *inputs]
        self.collect(refusal="mismatched input worker result")
        self.assertEqual(self.reads(), ["."])
        print("remote: simulated relay changed the attempt, result rejected (exit 2)")
        binding["command"] = [*relay_cmd, "correct", *inputs]
        self.check_scores(self.collect(), "pass")
        self.assertEqual(self.reads(), [".", "."])
        print("remote: retry accepted, 2 inventory SELECTs across both attempts")

    def federation(self):
        child = self.root / "app"
        child.mkdir()
        (child / "seikika.yaml").write_text(demo.PORTAL, encoding="utf-8")
        edge = "federation: {components: {billing: {directory: app, portal: seikika.yaml}}}"
        (self.root / "seikika.yaml").write_text(demo.PORTAL + edge, encoding="utf-8")
        self.plan["sources"].append(self.plan["sources"][0] | {"component": BILLING})
        self.collect("--tree", refusal="supply a worker or store")
        self.assertEqual(self.dispatches(), [])
        self.assertEqual(self.reads(), [])
        print("federation: missing child binding stopped both jobs (exit 2)")
        # Both databases belong to one controller-approved tree revision.
        self.state = "tree:org-17"
        set_tier(self.db, 1, self.state)
        billing_db = child / "inventory.sqlite"
        billing_db.write_bytes(self.db.read_bytes())
        set_tier(billing_db, 2, self.state)
        self.workers["bindings"].append(
            self.workers["bindings"][0]
            | {
                "component": BILLING,
                "command": self.command_for(BILLING, billing_db),
            }
        )
        tree = self.collect("--tree", *EXPORT)
        self.db.unlink()
        billing_db.unlink()
        replay = self.report("--tree", "--dataset", "export", *self.replay_args())
        for report in [tree, replay]:
            self.check_scores(report, "pass")
            (component,) = report["children"]
            self.assertEqual(component["key"], "billing")
            self.check_scores(component["report"], "fail")
        self.assertCountEqual(self.reads(), [".", BILLING])
        self.assertCountEqual(self.dispatches(), [".", BILLING])
        print(
            "federation: project:api passes at root and fails in billing, including replay"
        )

    def benchmark(self, consumers):
        live = [self.check_scores(self.collect(), "pass") for _ in range(consumers)]
        before = len(self.reads())
        cached = [
            self.check_scores(self.collect(policy="prefer-existing"), "pass")
            for _ in range(consumers)
        ]
        after = len(self.reads()) - before
        self.assertEqual(live, cached)
        self.assertEqual((before, after), (consumers, 1))
        self.assertEqual(len(self.dispatches()), consumers + 1)
        print(f"benchmark: {consumers} reports per policy, identical scores")
        print(
            f"inventory SELECTs: live={before}, prefer-existing={after}, saved={before - after}"
        )


def main():
    lessons = ["local", "sql", "ci", "remote", "federation", "benchmark"]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lesson", choices=[*lessons, "all"])
    parser.add_argument(
        "--tier",
        type=int,
        choices=[1, 2],
        help="API tier in the SQL lesson (default 1)",
    )
    parser.add_argument(
        "--wrong-state",
        action="store_true",
        help="end the SQL lesson after the expected rejection (exit 2)",
    )
    parser.add_argument(
        "--consumers", type=int, help="reports per policy in the benchmark (default 3)"
    )
    args = parser.parse_args()
    if args.wrong_state and args.lesson != "sql":
        parser.error("--wrong-state requires sql")
    if args.tier is not None and args.lesson not in ("sql", "all"):
        parser.error("--tier requires sql or all")
    if args.consumers is not None and args.lesson not in ("benchmark", "all"):
        parser.error("--consumers requires benchmark or all")
    if args.consumers is not None and not 2 <= args.consumers <= 25:
        parser.error("use between 2 and 25 consumers")
    for lesson in lessons if args.lesson == "all" else [args.lesson]:
        lab = Lab()
        try:
            lab.setUp()
            if lesson == "sql":
                lab.sql(args.tier or 1, args.wrong_state, args.lesson == "all")
            elif lesson == "benchmark":
                lab.benchmark(args.consumers or 3)
            else:
                getattr(lab, lesson)()
        finally:
            lab.doCleanups()


if __name__ == "__main__":
    if sys.argv[1:2] == ["--measure"]:
        measure(sys.argv[2], sys.argv[3], Path(sys.argv[4]))
    elif sys.argv[1:2] == ["--relay"]:
        relay(*sys.argv[2:])
    else:
        main()
