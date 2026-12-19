"""Original synthetic Cloudflare v4 cases. No account or service required."""

from copy import deepcopy
from itertools import combinations
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import Mock, patch
from urllib.error import HTTPError

import yaml
from fixtures import ROOT, inputs, setup
from cloudflare_live import CF, REFRESH, compare

ACCOUNT = "a" * 32
BASE = "accounts/" + ACCOUNT
OPTS = dict(features=list(CF["GROUPS"]), jurisdictions=["default", "eu"])


def api():
    return {
        BASE: dict(id=ACCOUNT),
        "zones": [
            dict(id=n, account=dict(id=ACCOUNT), name=domain, status="active")
            for n, domain in (("z", "example.invalid"), ("sub", "team.example.invalid"))
        ],
        BASE + "/members": [
            dict(
                id="m",
                email="sensitive",
                status="accepted",
                roles=[dict(id="r")],
                policies=[
                    dict(
                        id="policy",
                        access="allow",
                        permission_groups=[dict(id="p")],
                        resource_groups=[dict(id="b")],
                    )
                ],
            )
        ],
        BASE + "/iam/permission_groups": [dict(id="p")],
        BASE + "/iam/resource_groups": [dict(id="b")],
        BASE + "/roles": [dict(id="r")],
        "zones/z/dns_records": [
            dict(
                id="d", name="api.team.example.invalid", type="A", content="sensitive"
            ),
            dict(id="d2", type="TXT", name="a.b.team.example.invalid"),
        ],
        "zones/sub/dns_records": [],
        "zones/z/workers/routes": [dict(id="live", script="worker"), dict(id="bypass")],
        "zones/sub/workers/routes": [],
        BASE + "/workers/scripts": [
            dict(id="worker", observability=dict(enabled=True))
        ],
        BASE + "/access/apps": [
            dict(
                id="app",
                type="self_hosted",
                destinations=[
                    dict(uri="*.team.example.invalid/path"),
                    dict(type="private", uri="sensitive"),
                ],
                policies=[dict(id="p", decision="allow", include=["sensitive"])],
            )
        ],
        BASE + "/rulesets": [
            dict(id="entry", kind="root"),
            dict(id="unrelated", kind="managed"),
        ],
        BASE + "/rulesets/entry": dict(id="entry", kind="root", rules=[]),
        "zones/sub/rulesets": [],
        "zones/z/rulesets": [
            dict(id="entry", kind="zone"),
            dict(id="managed", kind="managed"),
            dict(id="inactive", kind="custom"),
        ],
        "zones/z/rulesets/entry": dict(
            id="entry",
            kind="zone",
            rules=[
                dict(
                    id="on",
                    action="execute",
                    enabled=True,
                    action_parameters={"id": "managed"},
                ),
                dict(
                    id="off",
                    action="execute",
                    enabled=False,
                    action_parameters={"id": "inactive"},
                ),
            ],
        ),
        BASE + "/r2/buckets": dict(buckets=[dict(name="demo")]),
        BASE + "/r2/buckets/demo/domains/managed": dict(enabled=False),
        BASE + "/r2/buckets/demo/domains/custom": dict(
            domains=[dict(enabled=True, zoneId="z")]
        ),
    }


def capture(data=None, options=OPTS):
    responses = api() if data is None else data

    def get(path, query, j):
        row = responses[path]
        if isinstance(row, Exception):
            raise row
        if j == "eu" and path.endswith("/custom"):
            row = dict(domains=[])
        info = {}
        if "page" in query:
            info = dict(
                count=len(row),
                total_count=len(row),
                page=1,
                total_pages=1 if row else 0,
            )
        return dict(success=True, result=row, result_info=info)

    return CF["collect"](CF["Reader"](get), ACCOUNT, **options)


def pair(raw):
    target = dict(
        options=OPTS,
        minimum={k: 0 for k in CF["KINDS"]},
        owners={r["key"]: "group:demo" for k in CF["KINDS"] for r in raw[k]},
    )
    return (
        dict(provider="cloudflare", scopes={ACCOUNT: target}),
        dict(provider="cloudflare", observed=time.time(), scopes={ACCOUNT: raw}),
    )


def conformance(case, root, name, plan, snap):
    settings = root / f"{name}-plan.json"
    source = root / f"{name}.json"
    settings.write_text(json.dumps(plan))
    source.write_text(json.dumps(snap))
    folder = root / f"cloud-{name}"
    records = yaml.safe_load((folder / "fragments/connector.yaml").read_text())[
        "connectors"
    ][0]["records"]
    config = dict(
        adapter=str(folder / "collect.py"),
        plan=str(settings),
        snapshot=str(source),
        records=records,
    )
    res = subprocess.run(
        [
            "seikika",
            "connector",
            "test",
            "--name",
            f"cloud-{name}",
            "--portal",
            root,
            "--config",
            json.dumps(config),
            "--",
            sys.executable,
            "-B",
            root / "cloud-inventory/stdio.py",
        ],
        capture_output=True,
        text=True,
        timeout=60,
        env=dict(os.environ, PYTHONPATH=str(ROOT / "extensions/connectors/python")),
    )
    case.assertEqual(res.returncode, 0, res.stdout + res.stderr)
    case.assertIn("0 failed", res.stdout)


class Collect(unittest.TestCase):
    def test_iam_and_legacy_catalogs_can_be_retired_independently(self):
        for feature, ignored in (
            ("iam", "/roles"),
            ("identity", "/iam/permission_groups"),
        ):
            endpoints = api()
            del endpoints[BASE + ignored]
            raw = capture(endpoints, dict(features=[feature], jurisdictions=[]))
            CF["counts"](raw, features=[feature])
            list(CF["normalize"](ACCOUNT, raw, {}))
            grants = list(CF["assignments"](ACCOUNT, raw))
            self.assertEqual(len(grants), 1)
            self.assertEqual(
                grants[0][2], "permission-group/p" if feature == "iam" else "role/r"
            )

    def test_minimized_links_and_boundaries(self):
        raw = capture()
        self.assertNotIn("sensitive", json.dumps(raw))
        self.assertTrue(all(raw[k] for k in CF["KINDS"]))
        self.assertEqual(raw["application"][0]["matches"], ["record/z/d"])
        self.assertIn("zone/sub", raw["application"][0]["parents"])
        self.assertNotIn("zone/z", raw["application"][0]["parents"])
        self.assertEqual([r["state"] for r in raw["bucket"]], ["public", "private"])
        self.assertEqual(
            [r["targets"] for r in raw["rule"]], [["ruleset/z/managed"], []]
        )
        self.assertEqual(len(raw["ruleset"]), 3)
        self.assertEqual(
            list(CF["assignments"](ACCOUNT, raw)),
            [
                ("member/m", "role/r", "role/r", ACCOUNT),
                (
                    "member/m",
                    "member-policy/m/policy/permission-group/p/resource-group/b",
                    "permission-group/p",
                    "resource-group/b",
                ),
            ],
        )
        raw["member-policy"][0]["state"] = "deny"
        self.assertEqual(len(list(CF["assignments"](ACCOUNT, raw))), 1)
        raw["member"][0]["state"] = "pending"
        self.assertFalse(list(CF["assignments"](ACCOUNT, raw)))

    def test_host_boundaries(self):
        links = CF["app_links"]
        app = dict(type="self_hosted", domain="api.test.invalid", destinations=[])
        zones = {"test.invalid": "z"}
        self.assertEqual(links(app, zones, {}), ([], []))
        del app["destinations"]
        self.assertEqual(links(app, zones, {}), (["z"], []))
        self.assertEqual(
            links(dict(app, domain="nottest.invalid"), zones, {}), ([], [])
        )
        self.assertEqual(links(dict(app, type="saas"), zones, {}), ([], []))
        self.assertEqual(
            CF["hostname"]("Bücher.example./path"), "xn--bcher-kva.example"
        )
        for invalid in ("127.0.0.1", "a.**.com", "https://u@example.invalid"):
            with self.assertRaises(ValueError):
                CF["hostname"](invalid)

    def test_failed_reads(self):
        for path in api():
            with self.subTest(path=path), self.assertRaises(CF["ReadFailure"]):
                capture({**api(), path: CF["ReadFailure"](403)})
        for wrong in (
            "account",
            "zone",
            "key",
            "rule",
            "dangling",
            "duplicate",
            "role",
        ):
            data = api()
            if wrong == "account":
                data[BASE]["id"] = "other"
            if wrong == "zone":
                data["zones"][0]["account"]["id"] = "other"
            if wrong == "key":
                data["zones"][0]["id"] = "../bad"
            if wrong == "rule":
                data["zones/z/rulesets/entry"]["id"] = "wrong"
            if wrong == "dangling":
                data[BASE + "/workers/scripts"] = []
            if wrong == "duplicate":
                data[BASE + "/members"] *= 2
            if wrong == "role":
                data[BASE + "/roles"] = []
            with self.subTest(case=wrong), self.assertRaises(ValueError):
                list(CF["normalize"](ACCOUNT, capture(data), {}))

    def test_wrong_reference_and_coverage_on_replay(self):
        for field, value in [
            ("parents", ["zone/sub"]),
            ("targets", ["role/r"]),
            ("matches", ["route/z/live"]),
        ]:
            raw = capture()
            raw["route"][0][field] = value
            with self.assertRaises(ValueError):
                list(CF["normalize"](ACCOUNT, raw, {}))
        with self.assertRaises(ValueError):
            CF["counts"](capture(), features=["identity"])
        for opts in (
            dict(features=["r2"]),
            dict(features=["typo"]),
            dict(features=["dns", "dns"]),
            dict(features=[], jurisdictions=["eu"]),
        ):
            with self.assertRaises(ValueError):
                CF["extra_kinds"](dict(options=opts))

    def test_pagination(self):
        def pages(replies, mode="page"):
            return list(
                CF["Reader"](Mock(side_effect=replies)).pages("zones", mode=mode)
            )

        def reply(**info):
            return dict(success=True, result=[{"id": "a"}], result_info=info)

        p1 = reply(page=1, total_pages=2, total_count=2)
        p2 = reply(page=2, total_pages=2, total_count=2)
        self.assertEqual(len(pages([p1, p2])), 2)
        self.assertEqual(len(pages([reply(cursor="next"), reply()], "cursor")), 2)
        for docs, mode in [
            ([p1, p1], "page"),
            ([p1, reply(page=2, total_pages=2, total_count=3)], "page"),
            ([reply(cursor="x")] * 2, "cursor"),
            ([reply(cursor="x")], "single"),
            ([reply(count=2)], "single"),
            ([dict(p1, success=False)], "page"),
            ([reply(has_more=True)], "cursor"),
        ]:
            with self.assertRaises(ValueError):
                pages(docs, mode)

    def test_get_retries_and_redirects(self):
        request = CF["request"]

        def err(status):
            return HTTPError("hidden", status, "secret", {"Retry-After": "3"}, None)

        with (
            patch.dict(os.environ, CLOUDFLARE_API_TOKEN="synthetic"),
            patch("urllib.request.build_opener") as builder,
            patch("time.sleep") as nap,
        ):
            opener = builder.return_value.open
            for status in [301, 302, 401, 403]:
                opener.side_effect = err(status)
                with self.assertRaises(CF["ReadFailure"]) as caught:
                    request("accounts", {})
                self.assertNotIn("secret", str(caught.exception))
            nap.assert_not_called()
            response = io.BytesIO(b'{"success":true}')
            response.status = 200
            opener.side_effect = [err(429), err(503), response]
            self.assertTrue(request("accounts", {})["success"])
            self.assertEqual([c.args[0] for c in nap.call_args_list], [3, 3])
            self.assertEqual(opener.call_args.args[0].method, "GET")
            self.assertIsNone(CF["NoRedirect"]().redirect_request(None))


class Consumer(unittest.TestCase):
    def test_independent_sdk_grader(self):
        result = {
            "report": {
                "scores": {
                    "cloudflare-observability": {"cloudflare-asset:a/role/x": {}}
                }
            }
        }
        self.assertEqual(compare("a", ["role/x"], result), {"role": 1})
        for ids in [[], ["role/y"], ["role/x"] * 2]:
            with self.assertRaises(ValueError):
                compare("a", ids, result)

    def test_all_combinations_and_telemetry(self):
        original = capture()
        plan, snap = pair(original)
        for size in range(5):
            for chosen in combinations(inputs(), size):
                plans = {"cloudflare": plan}
                snaps = {"cloudflare": snap}
                for name in chosen:
                    scope, raw, owners = inputs()[name]
                    plans[name] = dict(
                        provider=name,
                        scopes={
                            scope: dict(
                                owners=owners,
                                minimum={k: len(v) for k, v in raw.items()},
                            )
                        },
                    )
                    snaps[name] = dict(
                        provider=name, observed=time.time(), scopes={scope: raw}
                    )
                with self.subTest(providers=chosen):
                    result = REFRESH["evaluate"](plans, snaps)
                    self.assertEqual(len(result["stamps"]), size + 1)
                    self.assertEqual(
                        len(result["report"]["scores"]["cloudflare-observability"]),
                        sum(len(original[k]) for k in CF["KINDS"]),
                    )
        for state in ["enabled", "disabled", "unknown"]:
            raw = deepcopy(original)
            raw["script"][0]["state"] = state
            _, snapshot = pair(raw)
            item = REFRESH["evaluate"]({"cloudflare": plan}, {"cloudflare": snapshot})
            self.assertEqual(len(item["findings"]), int(state != "enabled"))

    def test_resident_conformance_and_walk(self):
        data = capture()
        plan, snap = pair(data)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            setup(
                root, {"cloudflare": (ACCOUNT, {k: data[k] for k in CF["KINDS"]}, {})}
            )
            conformance(self, root, "cloudflare", plan, snap)
            with (root / "seikika.yaml").open("a") as out:
                out.write("""
scorecards:
  - name: walks
    kind: CloudflareAsset
    owner: group:demo
    levels: [bronze]
    rules:
      - name: handler
        level: bronze
        check: "entity.title != 'zone/z' || entity.handlers == ['route/z/live -> script/worker']"
        evidence: "[entity.title]"
        fix: Check the deployed handler.
""")
            result = json.loads(
                subprocess.check_output(
                    ["seikika", "report", ".", "-o", "json"], cwd=root, timeout=60
                )
            )
            self.assertEqual(
                result["scores"]["walks"][f"cloudflare-asset:{ACCOUNT}/zone/z"][
                    "rules"
                ]["handler"],
                "pass",
            )


class Terraform(unittest.TestCase):
    def test_nested_calls_and_incomplete_evidence(self):
        address = "module.edge.cloudflare_workers_script.main"
        metadata = dict(
            address=address,
            mode="managed",
            type="cloudflare_workers_script",
            provider_name="registry.terraform.io/cloudflare/cloudflare",
        )
        values = dict(
            script_name="demo", account_id=ACCOUNT, observability=dict(enabled=True)
        )
        resource = dict(metadata, values=values)
        change = dict(
            metadata, change=dict(actions=["update"], after=values, after_unknown={})
        )
        doc = dict(
            format_version="1.2",
            complete=True,
            errored=False,
            resource_changes=[change],
            planned_values=dict(
                root_module=dict(child_modules=[dict(resources=[resource])])
            ),
        )

        def gate(plan, expected):
            run = subprocess.run(
                [
                    sys.executable,
                    "-B",
                    ROOT / "integrations/cloud/cloudflare_gate.py",
                    "--account",
                    ACCOUNT,
                    "-",
                ],
                input=json.dumps(plan),
                text=True,
                capture_output=True,
                timeout=40,
            )
            self.assertEqual(run.returncode, expected, run.stdout)
            self.assertEqual(
                json.loads(run.stdout)["status"], ("pass", "fail", "unknown")[expected]
            )
            self.assertNotIn("sensitive", run.stdout + run.stderr)

        gate(doc, 0)
        missing = deepcopy(doc)
        del missing["planned_values"]["root_module"]["child_modules"][0]["resources"][
            0
        ]["provider_name"]
        gate(missing, 2)
        values["observability"]["enabled"] = False
        gate(doc, 1)
        values["observability"] = None
        gate(doc, 1)
        values["observability"] = dict(enabled=True)
        for wrong in (
            "account",
            "unknown",
            "provider",
            "mismatch",
            "empty",
            "opaque",
            "incomplete",
            "duplicate",
        ):
            item = deepcopy(doc)
            row = item["resource_changes"][0]
            if wrong == "account":
                row["change"]["after"]["account_id"] = "sensitive"
            if wrong == "unknown":
                row["change"]["after_unknown"] = dict(observability=dict(enabled=True))
            if wrong == "provider":
                row["provider_name"] = "sensitive"
            if wrong == "mismatch":
                row["change"]["after"] = {}
            if wrong == "empty":
                item["resource_changes"] = []
            if wrong == "opaque":
                item["resource_changes"].append(
                    dict(mode="managed", type="cloudflare_workers_deployment")
                )
            if wrong == "incomplete":
                item["complete"] = False
            if wrong == "duplicate":
                item["resource_changes"] *= 2
            with self.subTest(case=wrong):
                gate(item, 2)


class Products(unittest.TestCase):
    def test_opt_in_projection_and_missing_feature(self):
        data = api()
        for key, (endpoint, field) in CF["EXTRA"].items():
            data[BASE + "/" + endpoint] = [{field: key, "config": "private"}]
        options = dict(features=list(CF["EXTRA"]), jurisdictions=[])
        raw = capture(data, options)
        self.assertNotIn("private", json.dumps(raw))
        counts = CF["counts"](raw, **options)
        self.assertTrue(all(counts[k] == 1 for k in CF["EXTRA"]))
        self.assertEqual(len(list(CF["normalize"](ACCOUNT, raw, {}))), 16)
        with self.assertRaises(ValueError):
            CF["counts"](raw, features=["kv"])
        del raw["kv"]
        with self.assertRaises(ValueError):
            CF["counts"](raw, **options)

    def test_counted_pages(self):
        def read(path, query, jurisdiction):
            page = query["page"]
            return dict(
                success=True,
                result=[dict(id=page)],
                result_info=dict(page=page, per_page=1, total_count=2),
            )

        self.assertEqual(
            list(CF["Reader"](read).pages("db", mode="count")), [{"id": 1}, {"id": 2}]
        )

        def missing(*args):
            return dict(read(*args), result=[])

        with self.assertRaises(ValueError):
            list(CF["Reader"](missing).pages("db", mode="count"))
