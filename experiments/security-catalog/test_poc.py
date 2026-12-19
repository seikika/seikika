"""Deterministic controls for the Seikika workload review."""

from collections import Counter
import json
import shutil
import tempfile
import subprocess
import sys
import time
import unittest
from pathlib import Path

from collect import KINDS
from changes import changes, paths


def example(n=1):
    lists = {
        k: [
            dict(
                kind=k + "List",
                requestToken="",
                metadata={"resourceVersion": "7"},
                items=[],
            )
        ]
        for k in KINDS
    }
    owners = {}

    def add(kind, name, **props):
        meta = dict(namespace=ns, name=name, uid=f"{ns}-{kind}-{name}")
        lists[kind][0]["items"].append(dict(metadata=meta, **props))
        return meta

    for i in range(n):
        ns = f"shop-{i}"
        owners[f"demo/{ns}/checkout"] = "group:payments"
        for account in ("worker", "default"):
            add("ServiceAccount", account)
        for name, app, route, account in [
            ("api", "checkout", "edge", "worker"),
            ("job", "checkout", "batch", "worker"),
            ("orphan", "unknown", "edge", "default"),
        ]:
            meta = add("Pod", name, spec={"serviceAccountName": account})
            meta["labels"] = {"app.kubernetes.io/name": app, "route": route}
        add(
            "Service",
            "gateway",
            spec=dict(type="LoadBalancer", selector={"route": "edge"}),
        )
        add(
            "Role",
            "config",
            rules=[dict(apiGroups=[""], resources=["configmaps"], verbs=["get"])],
        )
        add(
            "RoleBinding",
            "grant",
            roleRef=dict(kind="Role", name="config"),
            subjects=[dict(kind="ServiceAccount", name="worker", namespace=ns)],
        )
    return dict(cluster="demo", observed=time.time(), owners=owners, lists=lists)


def items(snap, kind):
    return snap["lists"][kind][0]["items"]


def report(snapshot, manifest=None, args=(), expect=0):
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        shutil.copyfile(HERE / "collect.py", root / "collect.py")
        (root / "seikika.yaml").write_text(manifest or MANIFEST)
        (root / "snapshot.json").write_text(json.dumps(snapshot))
        started = time.monotonic()
        run = subprocess.run(
            ["seikika", "report", ".", "-o", "json", *args],
            cwd=root,
            capture_output=True,
            text=True,
            timeout=120,
        )
        elapsed = time.monotonic() - started
        if run.returncode != expect:
            raise AssertionError((run.returncode, run.stderr[:800], run.stdout[:300]))
        if args:
            return run
        if expect == 2:
            if run.stdout.strip() or "coverage unknown" not in run.stderr:
                raise AssertionError(run.stderr)
            return
        return json.loads(run.stdout), elapsed


def failures(snap):
    scores = report(snap)[0]["scores"]["workload"]
    assert len(scores) == len(items(snap, "Pod"))
    return {
        (pid, key)
        for pid, result in scores.items()
        for key, outcome in result["rules"].items()
        if outcome != "pass"
    }


API = "pod:demo/shop-0/api"
ORPHAN = ("pod:demo/shop-0/orphan", "accountable")
REVIEW = (API, "review-access")
HERE = Path(__file__).resolve().parent
MANIFEST = (HERE / "seikika.yaml").read_text()


class Replacement(unittest.TestCase):
    def test_path_and_negative_controls(self):
        snap = example()
        self.assertEqual(failures(snap), {REVIEW, ORPHAN})
        path = report(snap)[0]["scores"]["workload"][API]["evidence"]["review-access"]
        self.assertEqual(
            path,
            [
                [
                    ["service:demo/shop-0/gateway"],
                    API,
                    "account:demo/shop-0/worker",
                    "binding:demo/shop-0/grant -> role:demo/shop-0/config",
                    "group:payments",
                ]
            ],
        )

    def test_full_rescan_after_repairs(self):
        snap = example()
        items(snap, "RoleBinding").clear()
        snap["owners"]["demo/shop-0/unknown"] = "group:platform"
        self.assertEqual(failures(snap), set())

    def test_namespace_and_cross_namespace_subject(self):
        snap = example(2)
        items(snap, "RoleBinding").pop()
        self.assertEqual(
            failures(snap), {REVIEW, ORPHAN, ("pod:demo/shop-1/orphan", "accountable")}
        )
        items(snap, "RoleBinding")[0]["subjects"][0]["namespace"] = "shop-1"
        self.assertEqual(
            failures(snap),
            {
                ("pod:demo/shop-1/api", "review-access"),
                ORPHAN,
                ("pod:demo/shop-1/orphan", "accountable"),
            },
        )

    def test_service_and_permission_controls(self):
        snap = example()
        spec = items(snap, "Service")[0]["spec"]
        spec["type"] = "ClusterIP"
        self.assertEqual(failures(snap), {ORPHAN})
        spec["type"] = "LoadBalancer"
        spec["selector"]["tier"] = "missing"
        self.assertEqual(failures(snap), {ORPHAN})
        del spec["selector"]["tier"]
        role = items(snap, "Role")[0]
        role["rules"] = [
            dict(apiGroups=[""], resources=["pods"], verbs=["get"]),
            dict(apiGroups=[""], resources=["configmaps"], verbs=["create"]),
        ]
        self.assertEqual(failures(snap), {ORPHAN})
        role["rules"] = [dict(apiGroups=["*"], resources=["*"], verbs=["*"])]
        self.assertEqual(failures(snap), {REVIEW, ORPHAN})

    def test_pagination(self):
        snap = example()
        pages = snap["lists"]["Pod"]
        pages.append(
            dict(
                kind="PodList",
                requestToken="next",
                metadata={"resourceVersion": "7"},
                items=[items(snap, "Pod").pop(0)],
            )
        )
        pages[0]["metadata"]["continue"] = "next"
        out = report(snap)[0]["scores"]["workload"]
        self.assertEqual(out[API]["rules"]["review-access"], "fail")
        pages[1]["metadata"]["resourceVersion"] = "8"
        report(snap, expect=2)
        pages.pop()
        report(snap, expect=2)

    def test_incomplete_inputs_stop_report(self):
        for change in [
            lambda s: s.update(observed=s["observed"] - 901),
            lambda s: s["lists"].pop("RoleBinding"),
            lambda s: items(s, "Role").clear(),
            lambda s: items(s, "Pod").clear(),
            lambda s: items(s, "Pod").append(items(s, "Pod")[0]),
            lambda s: items(s, "Service")[0]["spec"].pop("selector"),
            lambda s: items(s, "RoleBinding")[0]["roleRef"].update(kind="ClusterRole"),
            lambda s: items(s, "RoleBinding")[0]["subjects"][0].update(kind="Group"),
        ]:
            snap = example()
            change(snap)
            report(snap, expect=2)

    def test_computed_field_visibility(self):
        # Control and probe use the same inbound edge. One field is mapped, one computed.
        needle = "    fields: {title: {type: string}}"
        assert MANIFEST.count(needle) == 1
        manifest = (
            MANIFEST.replace(
                needle,
                """    fields:
      title: {type: string}
      mapped:
        type: boolean
        computed: "inbound.runsAs.exists(p, has(p.uid))"
      derived:
        type: boolean
        computed: "inbound.runsAs.exists(p, has(p.balancers))"
""",
            )
            + """
  - name: visibility
    kind: Account
    owner: group:platform
    levels: [bronze]
    rules:
      - {name: mapped, level: bronze, check: "entity.mapped"}
      - {name: derived, level: bronze, check: "entity.derived"}
"""
        )
        probe = report(example(), manifest)[0]["scores"]["visibility"][
            "account:demo/shop-0/worker"
        ]
        self.assertEqual(probe["rules"], {"mapped": "pass", "derived": "fail"})

    def test_blind_spot_silently_filtered_list(self):
        # A complete-looking but permission-filtered List defeats the snapshot contract.
        snap = example()
        snap["lists"]["RoleBinding"][0]["items"] = []
        self.assertEqual(failures(snap), {ORPHAN})

    def test_binding_churn_and_baseline(self):
        snap = example()
        before = report(snap)[0]
        with tempfile.TemporaryDirectory() as scratch:
            baseline = ("--baseline", str(Path(scratch) / "prior.json"))
            report(snap, args=(*baseline, "--update"))
            binding = items(snap, "RoleBinding")[0]
            binding["metadata"]["name"] = "different"
            report(snap, args=(*baseline, "--ci"))
            delta = changes(before, report(snap)[0])
            self.assertIn("/different ->", delta["added"][0][-1])
            self.assertIn("/grant ->", delta["noLongerObserved"][0][-1])
            items(snap, "RoleBinding").append(items(example(), "RoleBinding")[0])
            report(snap, args=baseline, expect=1)

    def test_change_of_owner_keeps_access_identity(self):
        snap = example()
        before = report(snap)[0]
        snap["owners"]["demo/shop-0/checkout"] = "group:ops"
        self.assertEqual(
            changes(before, report(snap)[0]), {"added": [], "noLongerObserved": []}
        )


def profile():
    for count, width in ((1, 1), (100, 1), (1000, 1), (100, 10)):
        times = []
        for _ in range(3):
            snap = example(count)
            for kind in ("RoleBinding", "Service"):
                rows = items(snap, kind)
                for row in list(rows):
                    for n in range(1, width):
                        meta = row["metadata"]
                        rows.append(
                            dict(
                                row,
                                metadata=dict(
                                    meta,
                                    name=f"{meta['name']}-{n}",
                                    uid=f"{meta['uid']}-{n}",
                                ),
                            )
                        )
            out, elapsed = report(snap)
            scores = out["scores"]["workload"]
            assert len(scores) == count * 3
            assert len(paths(out)) == count * width**2
            for rule in ("accountable", "review-access"):
                totals = Counter(score["rules"][rule] for score in scores.values())
                assert totals == {"pass": 2 * count, "fail": count}, totals
            times.append(round(elapsed, 3))
        print(
            json.dumps(
                dict(
                    namespaces=count,
                    records=(6 + 2 * width) * count,
                    pods=3 * count,
                    paths=count * width**2,
                    failedChecks=2 * count,
                    seconds=times,
                )
            ),
            flush=True,
        )


if __name__ == "__main__":
    if sys.argv[1:2] == ["demo"]:
        print(
            json.dumps(example(int(sys.argv[2]) if len(sys.argv) > 2 else 1), indent=2)
        )
    elif sys.argv[1:2] == ["profile"]:
        profile()
    else:
        unittest.main()
