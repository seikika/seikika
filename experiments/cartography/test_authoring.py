"""Exercise policy and adapter authoring with the real runner, offline."""

from copy import deepcopy
import json
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

from fixtures import ROOT

CLOUD = ROOT / "integrations/cloud"
ACCOUNT = "a" * 32


def load(name):
    with patch.object(sys, "path", [str(CLOUD), *sys.path]):
        return runpy.run_path(str(CLOUD / name))


class Authoring(unittest.TestCase):
    def test_wrangler(self):
        gate = CLOUD / "cloudflare_gate.py"
        base = dict(name="demo", account_id=ACCOUNT)
        target = dict(base, observability=dict(enabled=True))
        for kind, data, flags, expected in (
            ("json", json.dumps(target), [], 0),
            (
                "toml",
                f'name="demo"\naccount_id="{ACCOUNT}"\n[observability]\nenabled=false',
                [],
                1,
            ),
            (
                "json",
                json.dumps(dict(env={"test": target})),
                ["--environment", "test"],
                0,
            ),
            (
                "json",
                json.dumps(dict(env={"test": base})),
                ["--environment", "test"],
                2,
            ),
            ("json", json.dumps(dict(target, name="foreign")), [], 2),
            ("json", '{"name":"demo","name":"secret"}', [], 2),
            ("json", json.dumps(dict(target, observability={"enabled": 1})), [], 2),
        ):
            run = subprocess.run(
                [
                    sys.executable,
                    "-B",
                    gate,
                    "--wrangler",
                    kind,
                    "--worker",
                    "demo",
                    "--account",
                    ACCOUNT,
                    *flags,
                    "-",
                ],
                input=data,
                text=True,
                capture_output=True,
                timeout=60,
            )
            self.assertEqual(run.returncode, expected, run.stdout)
            self.assertNotIn("secret", run.stdout + run.stderr)

    def test_approvals_and_split_rollout(self):
        audit = load("standards.py")["audit"]
        raw = dict(
            scope=ACCOUNT,
            features=["workers", "kv"],
            script=[dict(key="script/demo")],
            kv=[dict(key="kv/cache")],
        )
        records = [
            dict(
                type="record",
                kind="worker-schedules",
                data=dict(worker="demo", cron=["0 * * * *"]),
            ),
            dict(
                type="record",
                kind="worker-deployments",
                data=dict(
                    worker="demo",
                    recent=[
                        dict(
                            versions=[
                                dict(versionId="v1", percentage=10),
                                dict(versionId="v2", percentage=90),
                            ]
                        )
                    ],
                ),
            ),
        ]
        policy = dict(
            account=ACCOUNT,
            schedules={},
            revisions=dict(demo=dict(v1="a" * 40)),
            retentionDays={"kv/cache": True},
        )
        self.assertEqual(len(audit(ACCOUNT, raw, policy, records)), 3)
        policy["schedules"]["demo"] = {"0 * * * *": "expire cache"}
        policy["retentionDays"]["kv/cache"] = 30
        policy["revisions"]["demo"]["v2"] = "b" * 40
        self.assertEqual(audit(ACCOUNT, raw, policy, records), [])
        for bad in (10, True, float("nan"), 120):
            altered = deepcopy(records)
            altered[1]["data"]["recent"][0]["versions"][1]["percentage"] = bad
            with self.assertRaises(ValueError):
                audit(ACCOUNT, raw, policy, altered)
        for frames in [records[:1], records * 2]:
            with self.assertRaises(ValueError):
                audit(ACCOUNT, raw, policy, frames)

    def test_generated_reader(self):
        generate = load("scaffold.py")["generate"]
        mapping = dict(
            provider="demo",
            kind="store",
            scope="tenant",
            id="key",
            title="label",
            region="zone",
            operation="listStores",
        )
        row = dict(tenant="trial", key="bucket", label="Example", zone="eu")
        sdk = dict(operation="listStores", items=[row])
        schema = dict(
            type="array",
            items=dict(type="object", properties={k: dict(type="string") for k in row}),
        )
        api = dict(
            openapi="3.0.3",
            paths={
                "/stores": {
                    "get": dict(
                        operationId="listStores",
                        responses={
                            "200": {
                                "content": {"application/json": dict(schema=schema)}
                            }
                        },
                    )
                }
            },
        )
        for source in (sdk, api):
            with tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                package = root / "cloud-demo"
                generate(source, mapping, package)
                self.assertEqual(
                    json.loads((package / "mapping.json").read_bytes()), mapping
                )
                with self.assertRaises(ValueError):
                    generate(source, mapping, package)
                with self.assertRaises(ValueError):
                    generate(source, dict(mapping, provider="../bad"), root / "unsafe")
                adapter = runpy.run_path(str(package / "collect.py"))
                with self.assertRaises(ValueError):
                    list(adapter["normalize"]("other", {"store": [row]}, {}))
                shutil.copytree(
                    CLOUD / "packages/cloud-inventory", root / "cloud-inventory"
                )
                plan = dict(
                    provider="demo",
                    scopes=dict(
                        trial=dict(
                            minimum=dict(store=1), owners=dict(bucket="group:team")
                        )
                    ),
                )
                (root / "demo-plan.json").write_text(json.dumps(plan))
                (root / "demo.json").write_text(
                    json.dumps(
                        dict(
                            provider="demo",
                            observed=time.time(),
                            scopes=dict(trial=dict(store=[row])),
                        )
                    )
                )
                (root / "seikika.yaml").write_text("""apiVersion: seikika.com/v1alpha1
portal: {name: demo, owner: group:platform, seikika: "0.1"}
include:
  - {package: cloud-inventory}
  - {package: cloud-demo, with: {runtime: cloud-inventory/collect.py}}
""")
                doc = json.loads(
                    subprocess.check_output(
                        ["seikika", "report", ".", "-o", "json"], cwd=root, timeout=60
                    )
                )
                self.assertEqual(
                    list(doc["scores"]["cloud-resource"]),
                    ["cloud-resource:demo/trial/store/bucket"],
                )
        broken = deepcopy(api)
        broken["paths"]["/stores"]["post"] = broken["paths"]["/stores"].pop("get")
        with self.assertRaises(ValueError):
            generate(broken, mapping, Path("unused"))
