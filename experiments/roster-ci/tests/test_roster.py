"""Check the public commands against a disposable consumer."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

CLI = Path(__file__).resolve().parents[1] / "roster.py"


class Roster(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.policy = self.root / "policy.json"
        self.source = self.root / "kit"
        self.member = self.source / "api" / "region" / "client.ts"
        self.member.parent.mkdir(parents=True)
        self.member.write_text("throw 1")
        self.spec = dict(directory="api", suffix=".ts", minimum=1, owner="sdk", why="Maintain examples")
        self.data = dict(version="roster/v1", families={"sample": self.spec})
        self.save()

    def save(self):
        self.policy.write_text(json.dumps(self.data))

    def read(self, *flags, code=0):
        result = subprocess.run([sys.executable, "-IB", CLI, self.source, self.policy, *flags],
                                text=True, capture_output=True, timeout=10)
        self.assertEqual(result.returncode, code, result.stderr + result.stdout)
        if code == 2:
            self.assertEqual(result.stdout, "")
        return result.stdout

    def row(self, **kw):
        return json.loads(self.read("--json", **kw))[0]

    def test_membership(self):
        before = self.row()
        self.assertEqual(before["members"], ["api/region/client.ts"])
        self.member.write_text("different")
        (self.member.parent / "demo.txt").touch()
        self.assertEqual(before, self.row())
        changed = self.member.rename(self.member.with_name("renamed.ts"))
        self.assertNotEqual(before["coverageHash"], self.row()["coverageHash"])
        self.assertEqual(before["revision"], self.row()["revision"])
        changed.unlink()
        self.assertIn("Restore", self.read(code=1))
        (self.source / "api").rename(self.source / "hidden")
        record = json.loads(self.read("--records"))
        self.assertEqual(record["data"], self.row(code=1))
        self.assertEqual(record["data"]["status"], "short")
        self.assertEqual(record["externalId"], "family:sample")

    def test_retirement(self):
        decisions = self.root / "approvals.json"
        flags = ("--retirements", decisions)
        entry = dict(owner="sdk", reason="Closed support", revision=self.row()["revision"])
        decisions.write_text(json.dumps(dict(sample=entry)))
        self.read(*flags, code=2)
        self.member.unlink()
        self.assertIn("retired", self.read(*flags))
        self.spec["minimum"] = 2
        self.save()
        self.read(*flags, code=2)
        self.spec["minimum"] = 1
        self.save()
        for key, value in (("sample", dict(entry, owner="else")), ("absent", entry),
                           ("sample", dict(entry, reason=" "))):
            decisions.write_text(json.dumps({key: value}))
            self.read(*flags, code=2)

    def test_unsafe_or_ambiguous(self):
        for k, v in (("directory", "../escape"), ("directory", "/"), ("directory", "x//y"),
                     ("suffix", ""), ("minimum", True), ("minimum", 0), ("extra", 1)):
            self.data["families"]["sample"] = dict(self.spec, **{k: v})
            self.save()
            self.read("--records", code=2)
        for raw in ('{"version":"roster/v1","families":{}}', '[]', '{"x":1,"x":2}', 'null'):
            self.policy.write_text(raw)
            self.read(code=2)

    def test_link_and_multifamily(self):
        self.data["families"]["aux"] = dict(self.spec, minimum=2)
        self.save()
        self.assertEqual([r["status"] for r in json.loads(self.read("--json", code=1))], ["short", "covered"])
        (self.member.parent / "more.ts").touch()
        self.read()
        (self.member.parent / "alias").symlink_to(self.member)
        self.read("--records", code=2)
        self.spec["directory"] = "alias/child"
        self.save()
        (self.source / "alias").symlink_to(self.root)
        self.read(code=2)


if __name__ == "__main__":
    unittest.main()
