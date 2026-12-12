"""Consumer-side regressions for accidentally mixed compiled releases."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import yaml

from compile import compile_packages, emit
from integrity import load_verified_bundle, seal_bundle
from records import DataError, object_digest
from test_engine import package


class ConsumerIntegrity(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        raw = package()
        self.local = self.root / "standard.yaml"
        self.local.write_text(yaml.safe_dump(raw, sort_keys=False))
        bundle, sources = compile_packages([self.local])
        self.dest = self.root / "bundle"
        emit(bundle, sources, self.dest)
        subject = {"kind": "Artifact", "id": "part-x", "revision": "r1", "phase": "review", "labels": {"tier": "release"}}
        receipt = {"contract": "local#sample@2", "contractDigest": bundle["contractDigests"]["local#sample@2"],
                   "phase": "review", "producer": {"name": "counter", "version": "1"},
                   "source": "observed.json", "subject": {k: subject[k] for k in ("kind", "id", "revision")},
                   "values": {"score": 0, "enabled": True}}
        (self.root / "s.json").write_text(json.dumps(subject))
        (self.root / "r.json").write_text(json.dumps([receipt]))

    def run_verdict(self, *args):
        return subprocess.run([sys.executable, "-S", self.dest / "validate.py",
                               "--subject", self.root / "s.json", "--receipts", self.root / "r.json", *args],
                              capture_output=True, text=True)

    def test_loosened_rule_never_reuses_original_passing_identity(self):
        self.assertEqual(self.run_verdict().returncode, 1)
        standard = self.dest / "standard.json"
        model = json.loads(standard.read_text())
        model["clauses"]["local#quality"]["check"]["all"][0]["op"] = "lte"
        standard.write_text(json.dumps(model))
        self.assertEqual(self.run_verdict().returncode, 3)
        seal_bundle(self.dest, model)  # emulate a refreshed file index over a stale semantic model
        result = self.run_verdict()
        self.assertEqual(result.returncode, 3)
        self.assertIn("definition digest mismatch", result.stdout)

    def test_sealed_source_runtime_guidance_and_external_pin(self):
        seal = json.loads((self.dest / "bundle-integrity.json").read_text())
        pin = seal["digest"]
        self.assertEqual(self.run_verdict("--expect-bundle-digest", pin).returncode, 1)
        self.assertEqual(self.run_verdict("--expect-bundle-digest", "different").returncode, 3)
        (self.dest / "notes.txt").write_text("Consumer-owned artifact")
        self.assertEqual(self.run_verdict().returncode, 1)
        for filename in ("sources/local/standard.yaml", "source-map.json", "standard.md",
                         "standard.html", ".opencodereview/rules/standards.md", "records.py"):
            target = self.dest / filename
            original = target.read_bytes()
            target.write_bytes(original + b"\n")
            with self.subTest(filename=filename), self.assertRaisesRegex(DataError, "modified"):
                load_verified_bundle(self.dest)
            target.write_bytes(original)
        seal["files"].pop("standard.html")
        seal["digest"] = object_digest(seal["files"])
        (self.dest / "bundle-integrity.json").write_text(json.dumps(seal))
        self.assertEqual(self.run_verdict().returncode, 3)

    def test_order_and_transitive_closure_consistency(self):
        for key, value, why in [("order", [], "incomplete clause index"), ("policyDigest", "stale", "policy digest")]:
            standard = self.dest / "standard.json"
            original = standard.read_bytes()
            model = json.loads(original)
            model[key] = value
            standard.write_text(json.dumps(model))
            seal_bundle(self.dest, model)
            with self.subTest(key=key), self.assertRaisesRegex(DataError, why):
                load_verified_bundle(self.dest)
            standard.write_bytes(original)


if __name__ == "__main__":
    unittest.main()
