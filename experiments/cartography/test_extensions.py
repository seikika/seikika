"""Adversarial and positive examples for the inventory and change gate."""

import json
import os
import sys
import yaml
import runpy
import subprocess
import tempfile
import unittest
from pathlib import Path

from fixtures import ROOT, inputs, setup
from test_inventory import provider

CLOUD = ROOT / "integrations/cloud"
GATE = runpy.run_path(str(CLOUD / "gate.py"))
ACCOUNT = "123456789012"
ROLE = f"arn:aws:iam::{ACCOUNT}:role/checkout"
PROFILE = f"arn:aws:iam::{ACCOUNT}:instance-profile/app"
POLICY = "arn:aws:iam::aws:policy/ReadOnlyAccess"
REGION = "us-east-1"


def aws():
    api = {
        "get-caller-identity": dict(Account=ACCOUNT),
        "list-buckets": dict(Buckets=[]),
        "list-roles": dict(Roles=[dict(Arn=ROLE, RoleName="checkout")]),
        "list-attached-role-policies": dict(AttachedPolicies=[dict(PolicyArn=POLICY)]),
        "list-instance-profiles": dict(
            InstanceProfiles=[dict(Arn=PROFILE, Roles=[dict(Arn=ROLE)])]
        ),
        "describe-vpcs": dict(Vpcs=[dict(VpcId="vpc-a")]),
        "describe-subnets": dict(Subnets=[dict(VpcId="vpc-a", SubnetId="subnet-a")]),
        "describe-security-groups": dict(
            SecurityGroups=[dict(VpcId="vpc-a", GroupId="sg-a")]
        ),
        "describe-instances": dict(
            Reservations=[
                dict(
                    Instances=[
                        dict(
                            InstanceId="i-1",
                            VpcId="vpc-a",
                            SubnetId="subnet-a",
                            SecurityGroups=[dict(GroupId="sg-a")],
                            IamInstanceProfile=dict(Arn=PROFILE),
                            Tags=["omitted"],
                        )
                    ]
                )
            ]
        ),
    }

    def fake(*args):
        if args[args.index("--profile") + 1] != ACCOUNT or (
            args[1] == "ec2" and args[args.index("--region") + 1] != REGION
        ):
            raise ValueError("wrong scope")
        return api[args[2]]

    return provider("aws")["fetch"](fake, ACCOUNT, [REGION])


class Evidence(unittest.TestCase):
    def test_connector_protocol(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            setup(root, inputs(2))
            for name in inputs():
                folder = root / ("cloud-" + name)
                records = yaml.safe_load(
                    (folder / "fragments/connector.yaml").read_text()
                )["connectors"][0]["records"]
                config = dict(
                    adapter=str(folder / "collect.py"),
                    plan=str(root / (name + "-plan.json")),
                    snapshot=str(root / (name + ".json")),
                    records=records,
                )
                with self.subTest(provider=name):
                    result = subprocess.run(
                        [
                            "seikika",
                            "connector",
                            "test",
                            "--name",
                            "cloud-" + name,
                            "--portal",
                            root,
                            "--config",
                            json.dumps(config),
                            "--",
                            sys.executable,
                            "-B",
                            root / "cloud-inventory/stdio.py",
                        ],
                        env=dict(
                            os.environ,
                            PYTHONPATH=str(ROOT / "extensions/connectors/python"),
                        ),
                        capture_output=True,
                        text=True,
                        timeout=60,
                    )
                    self.assertEqual(
                        result.returncode, 0, result.stdout + result.stderr
                    )
                    self.assertIn("0 failed", result.stdout)

    def test_iam_capture_contract(self):
        for name in ("gcp", "azure"):
            scope, raw, _ = inputs()[name]

            def fake(*args):
                self.assertIn(scope, args)
                if "get-iam-policy" in args:
                    return dict(
                        bindings=[dict(role="roles/viewer", members=["reviewer"])]
                    )
                if "assignment" in args:
                    return [
                        dict(
                            scope="/subscriptions/sub",
                            id="a",
                            principalId="reviewer",
                            roleDefinitionId="viewer",
                        )
                    ]
                return next(iter(raw.values()))

            mod = provider(name)
            observed = mod["fetch"](fake, scope, iam=True)
            self.assertEqual(mod["counts"](observed, iam=True)["assignments"], 1)
            self.assertEqual(
                list(mod["assignments"](scope, observed))[0][0], "reviewer"
            )

    def test_cloud_graph(self):
        data = inputs()
        compute = aws()
        self.assertNotIn("Tags", compute["Instances"][0])
        compute.pop("Regions")
        data["aws"] = (ACCOUNT, compute, {})
        data["gcp"][1]["assignments"] = [dict(members=["reader"], role="roles/viewer")]
        data["azure"][1]["assignments"] = [
            dict(
                scope="/subscriptions/sub",
                principalId="reader",
                roleDefinitionId="reader-role",
                id="grant-1",
            )
        ]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            setup(root, data)
            for name, scope in [("aws", ACCOUNT), ("gcp", "123"), ("azure", "sub")]:
                path = root / f"{name}-plan.json"
                plan = json.loads(path.read_text())
                plan["scopes"][scope]["options"] = (
                    {"regions": [REGION]} if name == "aws" else {"iam": True}
                )
                path.write_text(json.dumps(plan))
            path = root / "aws.json"
            payload = json.loads(path.read_text())
            payload["scopes"][ACCOUNT]["Regions"] = [REGION]
            path.write_text(json.dumps(payload))
            with (root / "seikika.yaml").open("a") as out:
                out.write(f"""
scorecards:
  - name: direct-assignments
    owner: group:platform
    kind: CloudPrincipal
    facets: {{summary: operator, details: operator}}
    levels: [bronze]
    rules:
      - name: one
        level: bronze
        check: size(entity.assignments) == 1
  - name: compute
    owner: group:platform
    kind: AwsInstance
    facets: {{summary: operator, details: operator}}
    levels: [bronze]
    rules:
      - name: joined
        level: bronze
        check: >-
          entity.networks == ['aws-vpc:{ACCOUNT}/{REGION}/vpc-a'] &&
          entity.attachedPolicies == ['{ROLE} | {POLICY}'] &&
          entity.securityGroups == ['sg-a']
""")
            scores = json.loads(
                subprocess.check_output(
                    ["seikika", "report", ".", "-o", "json"], cwd=root
                )
            )["scores"]
            self.assertEqual(
                set(scores["direct-assignments"]),
                {
                    f"principal:aws/{ACCOUNT}/{ROLE}",
                    "principal:gcp/123/reader",
                    "principal:azure/sub/reader",
                    "principal:kubernetes/demo/account:demo/shop-0/worker",
                },
            )
            for card in ["direct-assignments", "compute", "cloud-coverage"]:
                self.assertTrue(scores[card])
                for row in scores[card].values():
                    self.assertEqual(row["level"], "bronze", row)

    def test_invalid_topology(self):
        mod = provider("aws")
        with self.assertRaises(ValueError):
            mod["counts"](aws(), ["us-west-1"])
        for kind, key, bad in [
            ("SecurityGroups", "VpcId", "vpc-other"),
            ("Instances", "Profile", "other"),
            ("InstanceProfiles", "Roles", ["missing"]),
            ("Roles", "Arn", ROLE.replace(ACCOUNT, "000000000000")),
        ]:
            raw = aws()
            raw[kind][0][key] = bad
            with self.assertRaises(ValueError):
                list(mod["normalize"](ACCOUNT, raw, {}))

    def test_partial_iam(self):
        for name in ["gcp", "azure"]:
            mod = provider(name)
            with self.assertRaises(ValueError):
                mod["counts"](inputs()[name][1], iam=True)
            with self.assertRaises(ValueError):
                list(
                    mod["assignments"](
                        "demo",
                        {"assignments": [{"condition": {"expression": "conditional"}}]},
                    )
                )


def plan():
    values = dict(
        metadata=[{"labels": {"billing.example.com/center": "unknown-team"}}],
        spec=[{"type": "LoadBalancer"}],
    )
    native = dict(
        address="module.shop.kubernetes_service_v1.new",
        mode="managed",
        type="kubernetes_service_v1",
        provider_name="registry.terraform.io/hashicorp/kubernetes",
    )
    return dict(
        format_version="1.2",
        complete=True,
        errored=False,
        planned_values=dict(
            root_module=dict(
                child_modules=[dict(resources=[dict(native, values=values)])]
            )
        ),
        resource_changes=[
            dict(
                native,
                provider_name="registry.terraform.io/hashicorp/kubernetes",
                change=dict(after=values, actions=["create"], after_unknown={}),
            )
        ],
    )


class Standard(unittest.TestCase):
    def test_gate_rejects_unknown_inputs(self):
        with tempfile.TemporaryDirectory() as tmp:
            file = Path(tmp) / "plan.json"
            file.write_text(json.dumps(dict(plan(), complete=False)))
            run = subprocess.run(
                [sys.executable, "-B", CLOUD / "gate.py", "terraform", file],
                capture_output=True,
                text=True,
                timeout=10,
            )
            self.assertEqual(run.returncode, 2)
            self.assertEqual(json.loads(run.stdout)["status"], "unknown")

    def test_nested_module_and_company_policy(self):
        rows = list(GATE["proposed"](plan()))
        self.assertEqual(
            GATE["score"](
                [
                    *rows,
                    ("internal", "ClusterIP", ""),
                    ("paid", "LoadBalancer", "checkout"),
                    ("missing", "LoadBalancer", ""),
                ]
            ),
            {rows[0][0]: "fail", "paid": "pass", "internal": "pass", "missing": "fail"},
        )

    def test_incomplete_plans(self):
        for bad in [
            dict(complete=False),
            dict(errored=True),
            dict(resource_changes=[]),
        ]:
            with self.assertRaises(ValueError):
                list(GATE["proposed"](dict(plan(), **bad)))
        for key, field in (("metadata", "labels"), ("spec", "type")):
            doc = plan()
            doc["resource_changes"][0]["change"]["after_unknown"] = {
                key: [{field: True}]
            }
            with self.assertRaises(ValueError):
                list(GATE["proposed"](doc))
        with self.assertRaises(ValueError):
            GATE["score"]([])


if __name__ == "__main__":
    unittest.main()
