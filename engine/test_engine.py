import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

import yaml

from compile import compile_packages, emit, InputError
from validate import assess
from records import object_digest


def package(name="local"):
    return {"apiVersion": "standards.seikika.com/v1alpha1", "package": name, "version": "1.2.0",
            "title": "Native measurement", "contracts": {"sample": {"version": 2, "description": "Test per revision.",
            "fields": {"score": {"type": "number", "unit": "ratio", "description": "Measured ratio."},
                       "enabled": {"type": "boolean", "unit": "flag", "description": "Observed policy."}}}},
            "clauses": [{"id": "quality", "title": "Measure the sample", "must": "The score must exceed one half.",
                         "fix": "Correct the sample.", "rationale": "A minimum score is required.",
                         "applies": {"kind": "Artifact", "phases": ["review"], "labels": {"tier": "release"}},
                         "check": {"contract": "sample@2", "all": [{"field": "score", "op": "gt", "value": 0.5}]}}]}


def fixture_schema_digest(name):
    ref = name + "#sample@2"
    return object_digest({"id": ref, "schema": package(name)["contracts"]["sample"]})


class Tests(unittest.TestCase):
    def setUp(self):
        self.t = tempfile.TemporaryDirectory()
        self.addCleanup(self.t.cleanup)
        self.root = Path(self.t.name)
        self.pkg = package()
        self.subject = {"kind": "Artifact", "id": "lib-x", "revision": "deadbeef", "phase": "review", "labels": {"tier": "release"}}
        self.receipt = {"contract": "local#sample@2", "contractDigest": fixture_schema_digest("local"), "subject": {k: self.subject[k] for k in ("kind", "id", "revision")},
                        "phase": "review", "source": "out/data.json", "producer": {"name": "test", "version": "2.0"},
                        "values": {"score": .75, "enabled": True}}

    def compile(self, *pkgs):
        paths = []
        for i, pkg in enumerate(pkgs):
            path = self.root/str(i)/"standard.yaml"
            path.parent.mkdir(exist_ok=True)
            path.write_text(yaml.safe_dump(pkg, sort_keys=False))
            paths.append(path)
        return compile_packages(paths)

    def result(self, receipts, subject=None):
        bundle, _ = self.compile(self.pkg)
        return assess(bundle, self.subject if subject is None else subject, receipts)

    def test_portable_bundle(self):
        bundle, sources = self.compile(self.pkg)
        dest = self.root/"build"
        emit(bundle, sources, dest)
        relocated = self.root/"copy"
        shutil.copytree(dest, relocated)
        origin = json.loads((relocated/"source-map.json").read_text())["local#quality"]
        source = relocated/origin["file"]
        self.assertIn("id: quality", source.read_text().splitlines()[origin["line"]-1])
        self.assertEqual(origin["pointer"], "/clauses/0")
        s, r = self.root/"s.json", self.root/"r.json"
        s.write_text(json.dumps(self.subject))
        for data, expected in [([self.receipt], 0), ([], 2), ([{**self.receipt, "values": {"score": .1, "enabled": True}}], 1)]:
            r.write_text(json.dumps(data))
            proc = subprocess.run([sys.executable, str(relocated/"validate.py"), "--subject", str(s), "--receipts", str(r)],
                                  capture_output=True, text=True)
            self.assertEqual(proc.returncode, expected, proc.stdout+proc.stderr)
            self.assertEqual(json.loads(proc.stdout)["clauses"][0]["origin"], origin)
        for f in ("standard.html", "standard.md", "agent.md", ".opencodereview/rules/standards.md"):
            self.assertIn("local#quality", (relocated/f).read_text())
        self.assertTrue((relocated/"SKILL.md").is_file())

    def test_output_reuse_and_failed_compilation(self):
        bundle, sources = self.compile(self.pkg)
        dest = self.root/"build"
        dest.mkdir()
        emit(bundle, sources, dest)
        before = (dest/"standard.json").read_bytes()
        emit(bundle, sources, dest)
        other, other_sources = self.compile(package("different"))
        with self.assertRaisesRegex(InputError, "occupied output differs"):
            emit(other, other_sources, dest)
        self.assertFalse((dest/"sources/different").exists())
        (dest/"extra.txt").write_text("preserve user material")
        with self.assertRaisesRegex(InputError, "occupied output differs"):
            emit(bundle, sources, dest)
        invalid = self.root/"invalid.yaml"
        for content in ("clauses: []\nclauses: []\n", "{1: value, clauses: []}"):
            invalid.write_text(content)
            result = subprocess.run([sys.executable, str(Path(__file__).with_name("compile.py")),
                                     str(invalid), "--out", str(dest)], capture_output=True, text=True)
            self.assertEqual(result.returncode, 3)
            self.assertNotIn("Traceback", result.stderr)
            self.assertEqual(before, (dest/"standard.json").read_bytes())

    def test_malformed_clause_and_duplicate_id(self):
        c = self.pkg["clauses"][0]
        self.pkg["clauses"].append(c.copy())
        with self.assertRaisesRegex(InputError, "duplicate clause"):
            self.compile(self.pkg)
        for invalid in (None, False, "text", [], {"id": []}):
            self.pkg["clauses"] = [invalid]
            with self.assertRaises(InputError):
                self.compile(self.pkg)

    def test_scope(self):
        for edit, status in [({"labels": {}}, "unknown"), ({"labels": {"tier": "test"}}, "skipped"),
                             ({"phase": "deploy"}, "skipped"), ({"kind": "Other"}, "skipped")]:
            with self.subTest(edit=edit):
                result = self.result([self.receipt], {**self.subject, **edit})
                self.assertEqual(result["status"], status)

    def test_receipt_boundary(self):
        variants = [[], [self.receipt, self.receipt], [{**self.receipt, "phase": "deploy"}],
                    [{**self.receipt, "producer": {"name": "test"}}],
                    [{**self.receipt, "subject": {**self.receipt["subject"], "revision": "old"}}],
                    [{**self.receipt, "values": {"score": True, "enabled": True}}],
                    [{**self.receipt, "values": {"score": float("inf"), "enabled": True}}],
                    [{**self.receipt, "values": {"score": .75, "enabled": 1}}],
                    [{**self.receipt, "values": {"score": .75}}],
                    [{**self.receipt, "contract": "local#sample@1"}]]
        for i, rs in enumerate(variants):
            with self.subTest(case=i):
                self.assertEqual(self.result(rs)["status"], "unknown")

    def test_typed_relations(self):
        other = package("shared")
        self.pkg["clauses"][0]["requires"] = ["shared#quality"]
        other["clauses"][0]["seeAlso"] = ["local#quality"]
        self.pkg["clauses"][0]["seeAlso"] = ["shared#quality"]
        bundle, _ = self.compile(self.pkg, other)
        for rs, expected in [([self.receipt], "unknown"), ([self.receipt, {**self.receipt, "contract": "shared#sample@2", "contractDigest": fixture_schema_digest("shared"),
                                                 "values": {"score": 0, "enabled": True}}], "fail")]:
            result = assess(bundle, self.subject, rs)
            local, shared = result["clauses"]
            self.assertEqual((local["observed"], local["status"], local["blockers"]),
                             ("pass", "blocked", ["shared#quality"]))
            self.assertEqual(shared["status"], expected)
        other["clauses"][0]["requires"] = ["local#quality"]
        with self.assertRaisesRegex(InputError, "cycle"):
            self.compile(other, self.pkg)
        other["clauses"][0]["requires"] = []
        other["clauses"][0]["applies"]["kind"] = "Repository"
        with self.assertRaisesRegex(InputError, "cross-kind"):
            self.compile(other, self.pkg)

    def test_schema_digest_binds_receipt_meaning(self):
        current, _ = self.compile(self.pkg)
        ref = "local#sample@2"
        self.assertEqual(current["origins"]["local#quality"]["contractDigest"], self.receipt["contractDigest"])
        self.assertEqual(current["contractDigests"][ref], self.receipt["contractDigest"])
        self.assertEqual(assess(current, self.subject, [self.receipt])["status"], "pass")
        unsigned = {k: v for k, v in self.receipt.items() if k != "contractDigest"}
        self.assertEqual(assess(current, self.subject, [unsigned])["status"], "unknown")
        field = self.pkg["contracts"]["sample"]["fields"]["score"]
        field["unit"] = "percent"
        field["description"] = "Percent of relevant measurements."
        changed, _ = self.compile(self.pkg)
        report = assess(changed, self.subject, [self.receipt])
        self.assertEqual(report["status"], "unknown")
        self.assertIn("stale contractDigest", report["clauses"][0]["diagnostics"][0])
        self.assertIsNone(report["clauses"][0]["receiptDigest"])
        self.assertNotEqual(current["contractDigests"][ref], changed["contractDigests"][ref])

    def test_dependency_and_evidence_digests(self):
        import hashlib
        other = package("shared")
        self.pkg["clauses"][0]["requires"] = ["shared#quality"]
        rs = [self.receipt, {**self.receipt, "contract": "shared#sample@2", "contractDigest": fixture_schema_digest("shared")}]
        def replay(receipts):
            b, _ = self.compile(self.pkg, other)
            return assess(b, self.subject, receipts)
        first = replay(rs)
        local, shared = first["clauses"]
        self.assertEqual(local["receiptDigest"], "sha256:" + hashlib.sha256(
            json.dumps(rs[0], sort_keys=True, separators=(",", ":")).encode()).hexdigest())
        # A selected prerequisite's threshold changes; receipt content is identical.
        other["clauses"][0]["check"]["all"][0]["value"] = .9
        changed = replay(rs)
        now = changed["clauses"][0]
        self.assertEqual(now["origin"]["definitionDigest"], local["origin"]["definitionDigest"])
        self.assertEqual(now["bindingDigest"], local["bindingDigest"])
        self.assertNotEqual(now["policyClosureDigest"], local["policyClosureDigest"])
        self.assertNotEqual(changed["policyDigest"], first["policyDigest"])
        self.assertEqual(changed["evidenceDigest"], first["evidenceDigest"])
        # A matching record gets a new source locator; only evidence identities change.
        rs[1] = {**rs[1], "source": "out/replayed.json"}
        evidence_edit = replay(list(reversed(rs)))
        later = evidence_edit["clauses"][0]
        self.assertEqual(later["receiptDigest"], now["receiptDigest"])
        self.assertNotEqual(later["evidenceDigest"], now["evidenceDigest"])
        self.assertNotEqual(evidence_edit["evidenceDigest"], changed["evidenceDigest"])
        self.assertEqual(later["policyClosureDigest"], now["policyClosureDigest"])
        self.assertEqual(later["bindingDigest"], now["bindingDigest"])
        self.assertEqual(replay(rs)["evidenceDigest"], evidence_edit["evidenceDigest"])
        self.assertIsNone(replay(rs[:1])["evidenceDigest"])
        # Change the relation to informational: upstream measurements and definitions drop out.
        self.pkg["clauses"][0]["requires"] = []
        self.pkg["clauses"][0]["seeAlso"] = ["shared#quality"]
        info = replay(rs)["clauses"][0]
        self.assertNotEqual(info["policyClosureDigest"], later["policyClosureDigest"])
        other["clauses"][0]["check"]["all"][0]["value"] = .6
        rs[1] = {**rs[1], "source": "out/again.json"}
        self.assertEqual(info["policyClosureDigest"], replay(rs)["clauses"][0]["policyClosureDigest"])
        self.assertEqual(info["evidenceDigest"], replay(rs)["clauses"][0]["evidenceDigest"])

    def test_compile_errors(self):
        with self.assertRaisesRegex(InputError, "duplicate package"):
            self.compile(self.pkg, self.pkg)
        c = self.pkg["clauses"][0]
        for bad in ({"field": "enabled", "op": "gt", "value": False}, {"field": "enabled", "op": "eq", "value": 1},
                    {"field": "score", "op": "eq", "value": float("nan")}, {"field": "typo", "op": "eq", "value": 0}):
            with self.subTest(bad=bad):
                c["check"]["all"] = [bad]
                with self.assertRaises(InputError):
                    self.compile(self.pkg)
        self.pkg = package()
        self.pkg["clauses"][0]["seeAlso"] = ["other#quality"]
        with self.assertRaisesRegex(InputError, "unresolved"):
            self.compile(self.pkg)
        path = self.root/"bad.yaml"
        path.write_text("clauses: []\nclauses: []\n")
        with self.assertRaisesRegex(InputError, "duplicate key"):
            compile_packages([path])


if __name__ == "__main__":
    unittest.main()
