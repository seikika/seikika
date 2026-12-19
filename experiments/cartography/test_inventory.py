"""Exercise copied package consumers. No external accounts or network needed."""

import json
import runpy
import sqlite3
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

from fixtures import ROOT, inputs, setup

PACKAGES = ROOT / "integrations/cloud/packages"
HOST = runpy.run_path(str(PACKAGES / "cloud-inventory/collect.py"))
UPDATE = runpy.run_path(str(PACKAGES / "cloud-inventory/ledger.py"))["update"]


def provider(name):
    return runpy.run_path(str(PACKAGES / f"cloud-{name}/collect.py"))


class Inventory(unittest.TestCase):
    def portal(self, *providers):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        setup(
            self.root,
            {k: v for k, v in inputs(2).items() if not providers or k in providers},
        )

    def report(self, bad=False):
        run = subprocess.run(
            ["seikika", "report", ".", "-o", "json"],
            cwd=self.root,
            text=True,
            capture_output=True,
            timeout=60,
        )
        if bad:
            self.assertEqual(run.returncode, 2)
            self.assertIn("coverage unknown", run.stderr)
            self.assertFalse(run.stdout.strip())
            return
        self.assertEqual(run.returncode, 0, run.stderr)
        return json.loads(run.stdout)

    def test_independent_adoption(self):
        for name in inputs():
            with self.subTest(name=name):
                self.portal(name)
                scores = self.report()["scores"]
                self.assertEqual(len(scores["cloud-coverage"]), 1)
                self.assertEqual("workload" in scores, name == "kubernetes")
                self.assertTrue(
                    all(
                        v["rules"]["scoped"] == "pass"
                        for v in scores["cloud-resource"].values()
                    )
                )

    def test_join_and_path_churn(self):
        self.portal()
        db = sqlite3.connect(":memory:")
        self.addCleanup(db.close)
        report = self.report()
        scores = report["scores"]
        self.assertEqual(len(scores["cloud-coverage"]), 4)
        self.assertEqual(len(scores["cloud-resource"]), 9)
        self.assertEqual(scores["workload"]["pod:demo/shop-1/api"]["level"], "silver")
        failures = UPDATE(db, report)["added"]
        self.assertEqual(sum(k[1] == "review-access" for k in failures), 1)
        self.assertFalse(UPDATE(db, report)["added"])
        file = self.root / "kubernetes.json"
        snapshot = json.loads(file.read_text())
        binding = snapshot["scopes"]["demo"]["RoleBinding"][0]
        binding["metadata"]["name"] = "new"
        file.write_text(json.dumps(snapshot))
        change = UPDATE(db, self.report())
        self.assertIn("/new ->", change["added"][0][-1])
        self.assertIn("/grant ->", change["noLongerObserved"][0][-1])
        report["skippedConnectors"] = ["cloud-aws"]
        with self.assertRaises(ValueError):
            UPDATE(db, report)
        report["skippedConnectors"] = []
        scores["cloud-coverage"].popitem()
        with self.assertRaises(ValueError):
            UPDATE(db, report)
        self.assertEqual(db.execute("select count(*) from runs").fetchone()[0], 3)

    def test_protected_scope_and_identity(self):
        self.portal("kubernetes")
        file = self.root / "kubernetes.json"
        snap = json.loads(file.read_text())
        bindings = snap["scopes"]["demo"]["RoleBinding"]
        removed = bindings.pop()
        file.write_text(json.dumps(snap))
        self.report(bad=True)
        bindings.append(removed)
        removed["metadata"]["name"] = "other"
        file.write_text(json.dumps(snap))
        plan = self.root / "kubernetes-plan.json"
        settings = json.loads(plan.read_text())
        settings["scopes"]["demo"]["requiredIds"] = ["binding:demo/shop-1/grant"]
        plan.write_text(json.dumps(settings))
        self.report(bad=True)

    def test_cluster_role_and_remediation(self):
        self.portal("kubernetes")
        file = self.root / "kubernetes.json"
        snap = json.loads(file.read_text())
        raw = snap["scopes"]["demo"]
        raw["ClusterRole"] = [
            {"metadata": {"name": "global"}, "rules": raw["Role"][0]["rules"]}
        ]
        raw["ClusterRoleBinding"] = [
            dict(
                metadata=dict(name="bind"),
                roleRef=dict(kind="ClusterRole", name="global"),
                subjects=[
                    dict(kind="ServiceAccount", namespace="shop-1", name="worker")
                ],
            )
        ]
        file.write_text(json.dumps(snap))

        def status():
            return self.report()["scores"]["workload"]["pod:demo/shop-1/api"]["rules"][
                "review-access"
            ]

        self.assertEqual(status(), "fail")
        raw["ClusterRoleBinding"].clear()
        file.write_text(json.dumps(snap))
        self.assertEqual(status(), "pass")

    def test_guards(self):
        for name, (scope, raw, _) in inputs().items():
            module = provider(name)
            settings = dict(
                provider=name, scopes={scope: dict(minimum=module["counts"](raw))}
            )
            now = time.time()
            for snapshot in (
                dict(observed=now - 901, scopes={scope: raw}),
                dict(observed=now, scopes={}),
            ):
                with self.assertRaises(ValueError):
                    list(
                        HOST["replay"](
                            module, settings, dict(provider=name, **snapshot), now
                        )
                    )
        with self.assertRaises(ValueError):
            provider("aws")["counts"]({"Buckets": [], "NextToken": "more"})
        for name in ("gcp", "azure"):
            with self.assertRaises(ValueError):
                list(provider(name)["normalize"]("other", inputs()[name][1], {}))

    def test_read_only_capture_contract(self):
        for name, (scope, raw, _) in inputs().items():
            module = provider(name)

            def fake(*args):
                self.assertIn(scope, args)
                if name == "aws":
                    return {
                        "get-caller-identity": {"Account": scope},
                        "list-buckets": {"Buckets": [{"Name": "blue"}]},
                        "get-bucket-location": {"LocationConstraint": None},
                    }[args[2]]
                if name == "kubernetes":
                    i = module["PLURALS"].index(args[4])
                    return dict(metadata={}, items=raw[module["KINDS"][i]])
                return next(iter(raw.values()))

            data = module["fetch"](fake, scope)
            self.assertEqual(module["counts"](data), module["counts"](raw))
            if name == "kubernetes":
                self.assertNotIn("containers", data["Pod"][0]["spec"])
            if name == "aws":
                self.assertEqual(data["Buckets"][0]["Region"], "us-east-1")


if __name__ == "__main__":
    unittest.main()
