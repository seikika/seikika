"""Cross-read an original vector, an independent producer and a CLI export."""

import json
import os
import sqlite3
import subprocess
import tempfile
import unittest
from contextlib import closing
from pathlib import Path

from v1 import digest, inspect, produce

PORTAL = """apiVersion: seikika.com/v1alpha1
portal: {name: payments, owner: group:ops, seikika: "0.1"}
connectors:
  - {name: inventory, package: inventory, runtime: remote, records: [service]}
kinds:
  - name: Service
    identityFrom: [connector:inventory]
    fields:
      tier: {type: integer}
      team: {type: string}
    sources: {default: [connector:inventory], fields: {team: [native]}}
    map:
      - from: inventory/service
        id: "'service:' + record.name"
        set: "{'tier': record.tier}"
scorecards:
  - name: quality
    kind: Service
    owner: group:ops
    levels: [gold]
    rules:
      - {name: critical, level: gold, check: "entity.tier == 1", fix: "Check tier."}
"""

# Retain these exact bytes independently of the current writer. A new format
# gets another vector, never a refresh of this one.
ORIGINAL_ROW = b'{"type":"record","kind":"service","externalId":"service:api","data":{"name":"api","tier":1}}\n'
ORIGINAL_MANIFEST = b"""{
  "format":"seikika.dataset/1", "issuer":"ci", "scope":"acme",
  "portal":"payments", "state":{"scheme":"git","value":"abc"},
  "id":"original", "createdAt":1609459200, "extensions":{}, "requires":[],
  "parts":[{"type":"seikika.records/1","source":"inventory",
            "sha256":"29190e5aebd72f7b8811421561d67e1910014a9adc3688fe1629fe630d908741"}]
}
"""

ORIGINAL_FULL = b"""{
  "format":"seikika.dataset/1", "issuer":"ci", "scope":"acme",
  "portal":"payments", "state":{"scheme":"git","value":"abc"},
  "id":"original-full", "createdAt":1609459200, "extensions":{}, "requires":[],
  "snapshot":{
    "definition":"f7710fe42b135fd81c3ef599c9721e78a70277d959868a0aa2c43892b393643c",
    "fixtures":true, "tree":false, "skip":[], "version":2, "epoch":null
  },
  "parts":[
    {"type":"seikika.records/1","source":"inventory",
     "sha256":"29190e5aebd72f7b8811421561d67e1910014a9adc3688fe1629fe630d908741"},
    {"type":"seikika.records/1","source":"seikika",
     "sha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"},
    {"type":"seikika.records/1","source":"seikika-assessments",
     "sha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"},
    {"type":"seikika.native/1","source":".",
     "sha256":"40c45c982e51b273c4666620d4995ef3d1a8c96999ffc6e558ec3c67d40ba797"},
    {"type":"seikika.assessments/1","source":".",
     "sha256":"20c9e5ec5bbd1ed1ceb319dac4daffb5244525bbb42ae2a4e6956f229a63265b"},
    {"type":"seikika.publications/1","source":".",
     "sha256":"486a8f07711a55700e1ed31c536217c17f3135cc6340b4830bcb4f87bbc7072a"}
  ]
}
"""


def query(rows):
    """Run the portal rule independently in SQLite on the original lines."""
    with closing(sqlite3.connect(":memory:")) as db:
        db.execute("CREATE TABLE services(line TEXT)")
        db.executemany("INSERT INTO services VALUES (?)", ((s,) for s in rows))
        sql = """
            SELECT json_extract(line, '$.externalId'),
                   CASE json_extract(line, '$.data.tier')
                     WHEN 1 THEN 'pass' ELSE 'fail' END
            FROM services
        """
        return dict(db.execute(sql))


class Interchange(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.out = self.root / "export"
        (self.root / "seikika.yaml").write_bytes(PORTAL.encode())

    def report(self, *args, expected=0):
        result = subprocess.run(
            ["seikika", "report", ".", "-o", "json", "--input-state", "git:abc", *args],
            cwd=self.root,
            env={**os.environ, "SEIKIKA_CONNECTORS_DIR": str(self.root / "none")},
            capture_output=True,
            timeout=30,
        )
        self.assertEqual(result.returncode, expected, result.stderr)
        if expected:
            self.assertFalse(result.stdout)
            return
        return {
            subject: card["rules"]["critical"]
            for subject, card in json.loads(result.stdout)["scores"]["quality"].items()
        }

    def replay(self, pin, *, age=3600, expected=0):
        return self.report(
            "--dataset",
            self.out,
            "--inputs-sha256",
            pin,
            "--max-input-age",
            str(age),
            "--skip",
            "seikika,seikika-assessments",
            expected=expected,
        )

    def test_python_sql(self):
        pin = produce(self.out)
        self.assertEqual(
            query(inspect(self.out, pin)),
            {"service:api": "pass", "service:worker": "fail"},
        )
        with self.assertRaises(ValueError):
            inspect(self.out, "0" * 64)

    def test_original_bytes(self):
        self.out.mkdir()
        (self.out / "dataset.json").write_bytes(ORIGINAL_MANIFEST)
        (self.out / (digest(ORIGINAL_ROW) + ".ndjson")).write_bytes(ORIGINAL_ROW)
        pin = "73f593aa04f7ecfbd37ece567c2a283e867336d0eb8237c41a3a6410d2832b7a"
        # Historical vectors test decoding separately from age.
        self.replay(pin, expected=2)
        scores = self.replay(pin, age=1_000_000_000)
        self.assertEqual(scores, {"service:api": "pass"})
        self.assertEqual(query(inspect(self.out, pin)), scores)

    def test_original_snapshot(self):
        self.out.mkdir()
        (self.out / "dataset.json").write_bytes(ORIGINAL_FULL)
        native = b'{"entity":"service:api","field":"team","value":"group:ops","revision":3,"author":null,"at":null,"reason":null}\n'
        for stream in (ORIGINAL_ROW, native, b""):
            (self.out / (digest(stream) + ".ndjson")).write_bytes(stream)
        assessments = b'{"documents":[],"quoteProblems":{},"qualifiedAssessors":{}}'
        for document in (assessments, b'{"reports":[]}'):
            (self.out / (digest(document) + ".json")).write_bytes(document)
        pin = "72be11541df216106c7f43afcfc3126d4db56dff069d3469098543c88c0d2937"
        # One declaration, no packages or review grants. Verify the binding
        # independently of the encoder as well as the retained file bytes.
        binding = [[["seikika.yaml", digest(PORTAL.encode())]], [], []]
        self.assertEqual(
            digest(json.dumps(binding, separators=(",", ":")).encode()),
            json.loads(ORIGINAL_FULL)["snapshot"]["definition"],
        )
        expected = query(inspect(self.out, pin, full=True))
        self.assertEqual(expected, {"service:api": "pass"})
        scores = self.report(
            "--fixtures",
            "--dataset",
            self.out,
            "--inputs-sha256",
            pin,
            "--max-input-age",
            "1000000000",
        )
        self.assertEqual(scores, expected)

    def test_optional_and_required(self):
        pin = produce(
            self.out,
            extensions={"future": {"label": "β", "values": [None, 0.5, 2**63]}},
        )
        scores = self.replay(pin)
        self.assertEqual(scores, {"service:api": "pass", "service:worker": "fail"})
        self.assertEqual(query(inspect(self.out, pin)), scores)
        path = self.out / "dataset.json"
        future = json.loads(path.read_bytes())
        future.update(id="required", requires=["future"])
        changed = json.dumps(future).encode()
        path.write_bytes(changed)
        with self.assertRaises(ValueError):
            inspect(self.out, digest(changed))
        self.replay(digest(changed), expected=2)

    def test_changed_bytes(self):
        pin = produce(self.out)
        (part,) = self.out.glob("*.ndjson")
        part.write_bytes(part.read_bytes() + b" ")
        with self.assertRaises(ValueError):
            inspect(self.out, pin)
        self.replay(pin, expected=2)

    def test_cli_export(self):
        fixtures = self.root / "fixtures"
        fixtures.mkdir()
        (fixtures / "inventory.ndjson").write_bytes(ORIGINAL_ROW)
        native = dict(entity="service:api", field="team", value="group:ops", revision=3)
        (fixtures / "native.json").write_text(json.dumps([native]))
        scores = self.report(
            "--fixtures",
            "--export-dataset",
            self.out,
            "--dataset-id",
            "full",
            "--dataset-scope",
            "acme",
            "--dataset-issuer",
            "ci",
        )
        self.assertEqual(scores, {"service:api": "pass"})
        path = self.out / "dataset.json"
        encoded = path.read_bytes()
        self.assertEqual(query(inspect(self.out, digest(encoded), full=True)), scores)
        document = json.loads(encoded)
        self.assertEqual(document["snapshot"], json.loads(ORIGINAL_FULL)["snapshot"])
        document.update(id="next", extensions={"future": {"optional": True}})
        path.write_bytes(json.dumps(document).encode())
        new_pin = digest(path.read_bytes())
        self.assertEqual(query(inspect(self.out, new_pin, full=True)), scores)
        self.assertEqual(
            self.report(
                "--fixtures",
                "--dataset",
                self.out,
                "--inputs-sha256",
                new_pin,
                "--max-input-age",
                "3600",
            ),
            scores,
        )
        self.assertEqual(digest(path.read_bytes()), new_pin)


if __name__ == "__main__":
    unittest.main()
