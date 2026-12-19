"""Public reader, connector protocol and evidence-boundary regressions."""

from copy import deepcopy
from itertools import combinations
import json
import os
from pathlib import Path
import re
import sqlite3
import subprocess
import sys
import tempfile
from threading import Timer
import time
import unittest
from unittest.mock import patch

import yaml

import recheck
from fixtures import ROOT, inputs, setup
from test_extensions import GATE, aws, plan
from test_inventory import HOST, PACKAGES, UPDATE, provider

GATE_PATH = PACKAGES.parent / "gate.py"
KUBE = provider("kubernetes")


def run_gate(data):
    p = subprocess.run(
        [sys.executable, "-B", GATE_PATH, "terraform", "-"],
        input=data,
        text=True,
        capture_output=True,
        timeout=30,
    )
    return p.returncode, json.loads(p.stdout)


class Boundaries(unittest.TestCase):
    def test_strict_json(self):
        for value in (
            '{"x": 1, "x": 2}',
            '[{"v":1,"v":3}]',
            "NaN",
            "-Infinity",
            "1e999",
        ):
            with self.subTest(value=value), self.assertRaises(ValueError):
                HOST["decode"](value)
        self.assertEqual(HOST["decode"]('{"a":[1,0.5,null]}'), {"a": [1, 0.5, None]})

    def test_publication_is_exclusive_private_and_atomic(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "live.json"
            with self.assertRaises(ValueError):
                HOST["publish"](path, {"partial": [1, float("nan")]})
            self.assertEqual(list(path.parent.iterdir()), [])
            HOST["publish"](path, {"ok": 1})
            self.assertEqual(path.stat().st_mode & 0o077, 0)
            with self.assertRaises(FileExistsError):
                HOST["publish"](path, {"replacement": 2})
            self.assertEqual(json.loads(path.read_bytes()), {"ok": 1})
            self.assertEqual(list(path.parent.iterdir()), [path])

    def test_coverage_clock_and_shape(self):
        target = dict(minimum={"Buckets": 1})
        config = dict(provider="aws", scopes={"test": target})
        raw = inputs()["aws"][1]
        snap = dict(provider="aws", scopes={"test": raw})
        mod = provider("aws")

        def replay(stamp):
            return list(HOST["replay"](mod, config, dict(snap, observed=stamp), 2000))

        self.assertEqual(len(replay(1100)), 2)
        for stamp in (1099.99, 2000.01, True, None, float("nan"), float("inf")):
            with self.subTest(stamp=stamp), self.assertRaises(ValueError):
                replay(stamp)
        for bad in (
            dict(minimum={"Buckets": True}),
            dict(minimum={"Buckets": -1}),
            dict(owners={"a": ""}),
            dict(requiredIds=["a", "a"]),
            dict(requiredIds="foo"),
            dict(requiredID=["typo"]),
            dict(options={"region": ["us-east-1"]}),
            dict(options={"regions": None}),
        ):
            config["scopes"]["test"] = dict(target, **bad)
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                replay(2000)

    def test_capture_rejects_partial_pages_and_wrong_caller(self):
        mod = provider("aws")
        with self.assertRaises(ValueError):
            mod["fetch"](lambda *a: {"Account": "wrong"}, "test")
        for field in ("NextToken", "ContinuationToken", "NextMarker", "IsTruncated"):
            with self.assertRaises(ValueError):
                mod["counts"]({"Buckets": [], field: True})
        for name, field in (("gcp", "nextPageToken"), ("azure", "nextLink")):
            with self.assertRaises(ValueError):
                provider(name)["counts"](dict(inputs()[name][1], **{field: "more"}))
        with self.assertRaises(ValueError):
            KUBE["fetch"](
                lambda *a: {"items": [], "metadata": {"continue": "more"}}, "demo"
            )

    def test_multiple_regions_never_join_across_boundaries(self):
        data = aws()
        data["Regions"].append("us-west-1")
        for kind in ("Vpcs", "Subnets", "SecurityGroups", "Instances"):
            data[kind].append(dict(data[kind][0], Region="us-west-1"))
        mod = provider("aws")
        rows = list(mod["normalize"]("123456789012", data, {}))
        instances = [
            r for r in rows if isinstance(r, dict) and r["kind"] == "aws-instance"
        ]
        self.assertEqual(len(instances), 2)
        self.assertNotEqual(instances[0]["externalId"], instances[1]["externalId"])
        data["Subnets"].pop()
        with self.assertRaises(ValueError):
            list(mod["normalize"]("123456789012", data, {}))

    def test_role_and_selector_boundaries(self):
        raw = inputs(2)["kubernetes"][1]
        binding = raw["RoleBinding"][0]
        subject = binding["subjects"][0]
        subject["namespace"] = "shop-1"
        binding["subjects"] += [subject, dict(kind="Group", name="ignored")]
        raw["Role"][0]["rules"].insert(
            0, dict(nonResourceURLs=["/readyz"], verbs=["get"])
        )
        rows = {
            r["externalId"]: r["data"]
            for r in KUBE["normalize"]("demo", raw, {})
            if isinstance(r, dict)
        }
        self.assertEqual(
            rows["binding:demo/shop-0/grant"]["accounts"],
            ["account:demo/shop-1/worker"],
        )
        self.assertEqual(len(rows["role:demo/shop-0/config"]["rules"]), 1)
        self.assertEqual(
            set(rows["service:demo/shop-0/gateway"]["targets"]),
            {"pod:demo/shop-0/api", "pod:demo/shop-0/orphan"},
        )
        self.assertEqual(len(list(KUBE["assignments"]("demo", raw))), 2)
        for kind, mutation in [
            ("Service", dict(spec=dict(type="LoadBalancer"))),
            ("Pod", dict(spec=dict(serviceAccountName="missing"))),
            ("Role", dict(rules=[dict(verbs=["get"])])),
            (
                "RoleBinding",
                dict(roleRef=dict(kind="Role", name="config", apiGroup="other")),
            ),
            ("RoleBinding", dict(subjects=[dict(kind="Other", name="x")])),
            ("ServiceAccount", dict(metadata=dict(namespace="_", name="a"))),
        ]:
            invalid = deepcopy(raw)
            invalid[kind][0].update(mutation)
            with self.subTest(kind=kind), self.assertRaises(ValueError):
                list(KUBE["normalize"]("demo", invalid, {}))


class Receipts(unittest.TestCase):
    def test_replay_against_cartography_receipt(self):
        import run

        receipt = json.loads((recheck.HERE / "verification-current.json").read_bytes())
        rows = [
            r for r in receipt["runs"]["run"]["trials"] if r["arm"] == "cartography"
        ]
        self.assertEqual(len(rows), 9)
        for trial in rows:
            raw, expected = run.dataset(trial["size"], trial["trial"] - 1)
            with tempfile.TemporaryDirectory() as tmp:
                run.setup(Path(tmp), raw)
                current = run.seikika(Path(tmp))
            self.assertTrue(run.grade(expected, current))
            self.assertEqual(run.digest(current), trial["actual"])

    def test_changed_or_missing_trials(self):
        original = json.loads((recheck.HERE / "verification-current.json").read_bytes())
        # The receipt belongs to the measured revision. recheck.py verifies a
        # current checkout separately, including the entire Cargo.lock.
        hashes = dict(original["sources"])
        with patch.object(recheck, "sources", return_value=hashes):
            recheck.validate(original)
            for study in recheck.STUDIES:
                receipt = deepcopy(original)
                trials = receipt["runs"][study]["trials"]
                for field, wrong in (
                    ("exact", "false"),
                    ("rustDigest" if study == "scale" else "actual", "wrong"),
                    ("tick" if study == "scale" else "arm", "wrong"),
                ):
                    before = trials[0][field]
                    trials[0][field] = wrong
                    with (
                        self.subTest(study=study, field=field),
                        self.assertRaises(ValueError),
                    ):
                        recheck.validate(receipt)
                    trials[0][field] = before
                trials.pop()
                with self.assertRaises(ValueError):
                    recheck.validate(receipt)
            original["sources"].clear()
            with self.assertRaises(ValueError):
                recheck.validate(original)


class Plans(unittest.TestCase):
    def test_gate_reconciles_results_with_full_scores(self):
        summary = dict(failing={"approved-center": 1}, level="none")
        score = dict(
            evidence={"approved-center": ["gateway"]},
            level="none",
            rules={"approved-center": "fail"},
        )
        report = dict(
            format="seikika-report/v1",
            portal="chargeback",
            fixtures=False,
            skippedConnectors=[],
            scores={"chargeback": {"service:0": score}},
            results={"chargeback": {"service:0": summary}},
        )

        def evaluate():
            with patch.object(
                subprocess, "check_output", return_value=json.dumps(report)
            ):
                return GATE["score"]([("gateway", "LoadBalancer", "")])

        self.assertEqual(evaluate(), {"gateway": "fail"})
        for target, key, wrong in (
            (report, "format", "unknown"),
            (report, "fixtures", True),
            (report, "skippedConnectors", ["evidence"]),
            (report["results"], "chargeback", {}),
            (summary, "level", "bronze"),
            (summary, "failing", {"approved-center": 2}),
            (score, "rules", {"approved-center": "pass"}),
            (score, "evidence", {"approved-center": ["different"]}),
        ):
            saved = target[key]
            target[key] = wrong
            with self.subTest(field=key), self.assertRaises(GATE["ReviewRequired"]):
                evaluate()
            target[key] = saved

    def test_real_gate_stdin_and_unknown_inputs(self):
        doc = plan()
        row = doc["resource_changes"][0]
        row["change"]["after"]["metadata"][0]["labels"] = {
            "billing.example.com/center": "checkout"
        }
        self.assertEqual(run_gate(json.dumps(doc))[0], 0)
        row["change"]["after"]["metadata"][0]["labels"] = {}
        self.assertEqual(run_gate(json.dumps(doc))[0], 1)
        for invalid in (
            '{"token":"private","token":"private2"}',
            "{",
            json.dumps(dict(doc, complete=False)),
        ):
            status, reason = run_gate(invalid)
            self.assertEqual((status, reason["status"]), (2, "unknown"))
            self.assertNotIn("private", str(reason))

    def test_known_actions_and_unrelated_unknowns(self):
        for action in (
            ["update"],
            ["delete", "create"],
            ["create", "delete"],
            ["no-op"],
            ["create"],
        ):
            doc = plan()
            change = doc["resource_changes"][0]["change"]
            change.update(
                actions=action, after_unknown={"id": True, "metadata": [{"uid": True}]}
            )
            self.assertEqual(len(list(GATE["proposed"](doc))), 1)
        doc = plan()
        doc["resource_changes"].append(
            dict(
                mode="managed",
                type="kubernetes_service",
                address="kubernetes_service.removed",
                change={"actions": ["delete"], "after": None},
            )
        )
        self.assertEqual(len(list(GATE["proposed"](doc))), 1)

    def test_unreconciled_or_ambiguous_plans(self):
        for case in (
            "duplicate",
            "wrongtype",
            "wrongprovider",
            "wrongvalues",
            "opaque",
            "duplicate-change",
            "missing",
            "unknown",
            "bad-action",
            "partial-delete",
        ):
            doc = json.loads(json.dumps(plan()))
            resources = doc["planned_values"]["root_module"]["child_modules"][0][
                "resources"
            ]
            row = doc["resource_changes"][0]
            change = row["change"]
            if case == "duplicate":
                resources.append(resources[0])
            elif case == "wrongtype":
                resources[0]["type"] = "kubernetes_service"
            elif case == "wrongprovider":
                row["provider_name"] = "other"
            elif case == "wrongvalues":
                change["after"]["spec"][0]["type"] = "ClusterIP"
            elif case == "opaque":
                resources.append(dict(mode="managed", type="helm_release"))
            elif case == "duplicate-change":
                doc["resource_changes"].append(row)
            elif case == "missing":
                resources.clear()
            elif case == "unknown":
                change["after_unknown"] = {
                    "metadata": [{"labels": {"billing.example.com/center": True}}]
                }
            elif case == "bad-action":
                change["actions"] = ["forget"]
            elif case == "partial-delete":
                change.update(actions=["delete"], after=None)
            with self.subTest(case=case), self.assertRaises(ValueError):
                list(GATE["proposed"](doc))


class Documentation(unittest.TestCase):
    def test_published_scope_plans_match_adapters(self):
        for name in inputs():
            readme = (PACKAGES / f"cloud-{name}" / "README.md").read_text()
            samples = re.findall(r"```json\n(.*?)```", readme, re.DOTALL)
            with self.subTest(name=name):
                self.assertTrue(samples)
                for text in samples:
                    self.assertTrue(HOST["plan"](provider(name), HOST["decode"](text)))

    def test_walkthrough_and_compiled_standard(self):
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run(
                [sys.executable, "-B", GATE_PATH.parent / "examples/verify.py"],
                check=True,
                cwd=tmp,
                timeout=100,
                stdout=subprocess.PIPE,
            )
        subprocess.run(
            [
                "seikika",
                "skills",
                "compile",
                "integrations/cloud/recipe.json",
                "--format",
                "review-rule",
                "--check",
                "integrations/cloud/allocate-load-balancer.md",
            ],
            check=True,
            cwd=ROOT,
            timeout=45,
        )


class Consumer(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def report(self):
        return json.loads(
            subprocess.check_output(
                ["seikika", "report", ".", "-o", "json"], cwd=self.root, timeout=60
            )
        )

    def test_all_provider_combinations(self):
        for n in range(1, 5):
            for names in combinations(inputs(), n):
                with self.subTest(names=names), tempfile.TemporaryDirectory() as path:
                    data = inputs()
                    setup(Path(path), {k: data[k] for k in names})
                    r = json.loads(
                        subprocess.check_output(
                            ["seikika", "report", ".", "-o", "json"],
                            cwd=path,
                            timeout=60,
                        )
                    )
                    self.assertEqual(len(r["scores"]["cloud-coverage"]), n)
                    with sqlite3.connect(":memory:") as db:
                        self.assertEqual(UPDATE(db, r)["run"], 1)

    def test_ledger_rejects_partial_or_stale_results_without_writes(self):
        setup(self.root, inputs())
        r = self.report()
        db = sqlite3.connect(":memory:")
        self.addCleanup(db.close)
        self.assertTrue(UPDATE(db, r)["added"])
        for bad in (
            "summary",
            "row",
            "workload",
            "count",
            "time",
            "backwards",
            "status",
            "evidence",
            "domain",
        ):
            doc = deepcopy(r)
            scores = doc["scores"]
            scope = next(iter(scores["cloud-coverage"].values()))
            if bad == "summary":
                doc["results"]["workload"].popitem()
            elif bad == "row":
                for view in ("results", "scores"):
                    doc[view]["cloud-resource"].pop(
                        "cloud-resource:aws/123456789012/bucket/blue"
                    )
            elif bad == "workload":
                for view in ("results", "scores"):
                    doc[view]["workload"].pop("pod:demo/shop-0/api")
            elif bad == "count":
                scope["values"]["reconciled"] += 1
            elif bad == "time":
                scope["values"]["timestamped"] -= 901
            elif bad == "backwards":
                scope["values"]["timestamped"] -= 1
            elif bad == "status":
                scores["workload"]["pod:demo/shop-0/job"]["rules"]["review-access"] = (
                    "unknown"
                )
            elif bad == "evidence":
                scores["workload"]["pod:demo/shop-0/api"]["evidence"]["review-access"][
                    0
                ][0] = []
            elif bad == "domain":
                doc["portal"] = "other"
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                UPDATE(db, doc)
        self.assertEqual(UPDATE(db, r), {"run": 2, "added": [], "noLongerObserved": []})

    def test_grant_removal_and_restore(self):
        setup(self.root, {"kubernetes": inputs()["kubernetes"]})
        file = self.root / "kubernetes.json"
        snap = json.loads(file.read_bytes())
        rules = snap["scopes"]["demo"]["Role"][0]["rules"]
        db = sqlite3.connect(":memory:")
        self.addCleanup(db.close)

        def tick():
            snap["observed"] = time.time()
            file.write_text(json.dumps(snap))
            return UPDATE(db, self.report())

        rules[0].update(apiGroups=["*"], verbs=["*"], resources=["*"])
        added = [k for k in tick()["added"] if k[1] == "review-access"]
        self.assertEqual(len(added), 1)
        rules.clear()
        self.assertEqual(tick()["noLongerObserved"], added)
        rules.append(dict(apiGroups=[""], resources=["configmaps"], verbs=["get"]))
        self.assertEqual(tick()["added"], added)

    def test_resident_resync_removal_failure_and_recovery(self):
        setup(self.root, {"aws": inputs()["aws"]})
        records = yaml.safe_load(
            (self.root / "cloud-aws/fragments/connector.yaml").read_text()
        )["connectors"][0]["records"]
        config = dict(
            records=records,
            adapter="cloud-aws/collect.py",
            plan="aws-plan.json",
            snapshot="aws.json",
        )
        path = self.root / "aws-plan.json"
        settings = json.loads(path.read_text())
        settings["scopes"]["123456789012"]["minimum"]["Buckets"] = 0
        path.write_text(json.dumps(settings))
        file = self.root / "aws.json"
        snapshot = json.loads(file.read_bytes())
        env = dict(
            os.environ,
            PYTHONPATH=str(ROOT / "extensions/connectors/python"),
            SEIKIKA_CONNECTOR_CONFIG=json.dumps(config),
        )
        with subprocess.Popen(
            [sys.executable, "-B", "cloud-inventory/stdio.py"],
            cwd=self.root,
            env=env,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
        ) as proc:
            # Keep a stalled or unterminated protocol frame from hanging the suite.
            timeout = Timer(30, proc.kill)
            timeout.start()
            try:
                self.assertEqual(json.loads(proc.stdout.readline())["type"], "register")

                def send(obj):
                    proc.stdin.write(json.dumps(obj) + "\n")
                    proc.stdin.flush()

                send(dict(type="welcome", protocol="v1", features=[]))
                for i in range(4):
                    if i == 1:
                        file.write_text(
                            json.dumps(dict(snapshot, observed=time.time() - 901))
                        )
                    elif i == 2:
                        file.write_text(
                            json.dumps(
                                dict(snapshot, scopes={"123456789012": {"Buckets": []}})
                            )
                        )
                    elif i == 3:
                        file.write_text(json.dumps(snapshot))
                    cid = f"cmd_{i}"
                    send(
                        dict(
                            type="command",
                            command="resync",
                            command_id=cid,
                            kinds=records,
                        )
                    )
                    frames = []
                    while True:
                        row = json.loads(proc.stdout.readline())
                        self.assertEqual(row["command_id"], cid)
                        frames.append(row)
                        if row["type"] == "complete":
                            break
                    if i == 1:
                        self.assertEqual(
                            [f["type"] for f in frames], ["ack", "complete"]
                        )
                        self.assertEqual(row["status"], "failed")
                    else:
                        self.assertEqual(row["status"], "succeeded")
                        self.assertEqual(
                            [
                                f["kind"]
                                for f in frames
                                if f["type"] == "snapshot_complete"
                            ],
                            records,
                        )
                        self.assertEqual(row["counts"]["records"], 1 if i == 2 else 2)
            finally:
                proc.stdin.close()
                try:
                    self.assertEqual(proc.wait(timeout=5), 0)
                finally:
                    timeout.cancel()
                    if proc.poll() is None:
                        proc.kill()


if __name__ == "__main__":
    unittest.main()
