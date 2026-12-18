"""Capture a private component tree once and replay it in a second checkout."""

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

ROOT = """apiVersion: seikika.com/v1alpha1
portal: {name: company, owner: group:ops, seikika: "0.1"}
federation:
  components: {payments: {directory: payments}}
"""

TEAM = """apiVersion: seikika.com/v1alpha1
portal: {name: payments, owner: group:ops, seikika: "0.1"}
connectors:
  - {name: inventory, package: inventory, runtime: remote, records: [service]}
kinds:
  - name: Service
    identityFrom: [connector:inventory]
    fields:
      tier: {type: string}
      notes: {type: string, facet: security}
    sources: {default: [connector:inventory], fields: {tier: [native]}}
    relations: {uses: {to: Service, many: false}}
    map:
      - from: inventory/service
        id: "'service:' + record.name"
        set: "{'notes': record.notes}"
        relations: {uses: "record.dependencies"}
federation:
  reportSources:
    gateway:
      title: Gateway
      audience: public
      command: """
PUBLISH = """from pathlib import Path
with Path("calls").open("a") as log:
    log.write("read")
print('{"portal":"Gateway","catalog":{},"scorecards":{},"scores":{}}')
"""


def checkout(root):
    portal = root / "payments" / ".seikika"
    fixtures = portal / "fixtures"
    fixtures.mkdir(parents=True)
    (root / ".seikika").mkdir()
    (root / ".seikika/seikika.yaml").write_text(ROOT)
    command = json.dumps([sys.executable, "-I", "-c", PUBLISH])
    (portal / "seikika.yaml").write_text(TEAM + command)
    native = dict(entity="service:api", field="tier", value="gold", revision=3)
    (fixtures / "native.json").write_text(json.dumps([native]))
    with (fixtures / "inventory.ndjson").open("w") as out:
        for name, deps in [("api", ["service:db"]), ("db", [])]:
            data = dict(name=name, dependencies=deps, notes="private-case")
            row = dict(
                type="record", kind="service", externalId=f"service:{name}", data=data
            )
            print(json.dumps(row), file=out)


class Federation(unittest.TestCase):
    def report(self, root, *arguments, expected=0):
        result = subprocess.run(
            ["seikika", "report", ".seikika", "--tree", "--fixtures", *arguments],
            cwd=root,
            capture_output=True,
            env={**os.environ, "SEIKIKA_CONNECTORS_DIR": str(root)},
            timeout=20,
        )
        self.assertEqual(result.returncode, expected, result.stderr)
        if expected:
            self.assertFalse(result.stdout)
            return
        self.assertNotIn(b"private-case", result.stdout)
        team = json.loads(result.stdout)["children"][0]["report"]
        self.assertEqual(team["children"][0]["report"]["portal"], "Gateway")
        api = team["entities"]["service:api"]
        self.assertEqual(api["fields"]["tier"], "gold")
        self.assertEqual(api["relations"]["out"][0]["to"], "service:db")
        return api

    def test_one_read(self):
        with tempfile.TemporaryDirectory() as work:
            writer = Path(work) / "writer"
            reader = Path(work) / "reader"
            bundle = Path(work) / "private"
            checkout(writer)
            state = ["--input-state", "tree:demo"]
            first = self.report(writer, "--capture-inputs", bundle, *state)
            pin = hashlib.sha256(bundle.read_bytes()).hexdigest()
            self.assertIn(b"private-case", bundle.read_bytes())
            self.assertEqual((writer / "payments/.seikika/calls").read_text(), "read")
            shutil.copytree(
                writer, reader, ignore=shutil.ignore_patterns("fixtures", "calls")
            )
            shutil.rmtree(writer)
            read = [
                "--replay-inputs",
                bundle,
                "--inputs-sha256",
                pin,
                "--max-input-age",
            ]
            self.assertEqual(first, self.report(reader, *read, "3600", *state))
            self.report(
                reader, *read, "3600", "--input-state", "tree:other", expected=2
            )
            time.sleep(2)
            self.report(reader, *read, "1", *state, expected=2)
            bundle.write_bytes(bundle.read_bytes() + b" ")
            self.report(reader, *read, "3600", *state, expected=2)
            self.assertFalse((reader / "payments/.seikika/calls").exists())


if __name__ == "__main__":
    unittest.main()
