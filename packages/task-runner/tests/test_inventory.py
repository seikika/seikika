"""Exercise the portable package in disposable, inert source trees."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

import yaml

PACKAGE = Path(__file__).resolve().parents[1]


class Inventory(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.packs = self.root / "packs"
        shutil.copytree(PACKAGE / "declarations", self.packs)
        self.workflow = self.root / ".github/workflows/check.yml"
        self.workflow.parent.mkdir(parents=True)

    def ci(self, command, **options):
        self.workflow.write_text(yaml.safe_dump({"on": "pull_request", "jobs": {
            "checks": {"steps": [{"run": command, **options}]}}}))

    def run_reader(self, *options, fail=False):
        cmd = [sys.executable, "-IB", PACKAGE / "inventory.py", self.root, "--declarations", self.packs]
        result = subprocess.run([*cmd, *options], capture_output=True, text=True)
        if fail:
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(result.stdout, "")
            return result.stderr
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout

    def rows(self, *args):
        return {p["practice"]: p for p in json.loads(self.run_reader("--json", *args))["practices"]}

    def test_custom_command_needs_no_reader_change(self):
        self.ci("gofmt -l .")
        self.assertNotIn("formatting", self.rows())
        pack = dict(name="go", kind="practice", version=1, practice="formatting",
                    commands=[["gofmt", "-l"]], exclude=[], limits="Look at the exit status.")
        (self.packs / "go.json").write_text(json.dumps(pack))
        self.assertEqual(self.rows()["formatting"]["ci"], ["direct"])
        pack["commands"] = [["cargo"]]
        (self.packs / "go.json").write_text(json.dumps(pack))
        self.assertIn("ambiguous", self.run_reader(fail=True))

    def test_runner_contributions(self):
        (self.root / ".cargo").mkdir()
        (self.root / ".cargo/config.toml").write_text('[alias]\nverify=["clippy","--tests"]')
        (self.root / "mise.toml").write_text('[tasks.ci]\nrun=[{task="rust"}]\n[tasks.rust]\nrun="cargo verify"')
        (self.root / "AGENTS.md").write_text("Use these\n```sh\ncargo +stable verify\n```")
        self.ci("mise run ci")
        self.assertEqual(self.rows()["clippy"]["shared"], ["cargo:verify"])
        rows = [json.loads(raw)["data"] for raw in self.run_reader("--records").splitlines()]
        self.assertEqual(next(r for r in rows if r["practice"] == "clippy")["shared"], ["cargo:verify"])
        (self.packs / "cargo.json").unlink()
        self.assertFalse(self.rows()["clippy"]["ci"])

    def test_working_directory_and_gate(self):
        pkg = self.root / "ui"
        pkg.mkdir()
        for directory in [pkg, self.root]:
            (directory / "package.json").write_text('{"scripts":{"check":"pnpm exec tsc"}}')
        (self.root / "AGENTS.md").write_text("Use `npm run check`.")
        self.ci("pnpm check", **{"working-directory": "ui", "continue-on-error": True})
        row = self.rows()["types"]
        self.assertEqual(row["ci"], ["npm:check"])
        self.assertFalse(row["shared"])
        self.assertIn("inspect triggers and failure handling", row["review"])
        self.assertEqual(row["enforcement"], "unknown")
        self.ci("npm run check", **{"working-directory": "${{matrix.path}}"})
        self.assertFalse(self.rows()["types"]["ci"])

    def test_forwarded_arguments_need_review(self):
        (self.root / "package.json").write_text('{"scripts":{"check":"tsc"}}')
        self.ci("npm run check -- --noCheck\npnpm check --help")
        self.assertFalse(self.rows()["types"]["ci"])
        self.assertEqual(json.loads(self.run_reader("--json"))["unresolved"], 2)

    def test_unknown_is_not_success(self):
        self.ci("echo eslint\nnode hidden.js\ntsc --noCheck\ncargo clippy --help\ncargo clippy -V")
        self.assertTrue(all(not row["ci"] for row in self.rows().values()))
        self.assertGreater(json.loads(self.run_reader("--json"))["unresolved"], 0)
        self.ci("echo $VERSION\nnpx eslint .")
        self.assertEqual(self.rows()["lint"]["ci"], ["direct"])
        self.ci("cd sub\nnpx eslint .")
        self.assertFalse(self.rows()["lint"]["ci"])

    def test_wrapper_expires_and_symlinks_fail(self):
        self.ci("node custom.js")
        path = self.root / "custom.js"
        path.write_text("this is never evaluated")
        hints = self.root / "hints.json"
        hints.write_text(json.dumps([dict(source="custom.js", argv=["node", "custom.js"],
                                          invokes=["eslint"], sha256=hashlib.sha256(path.read_bytes()).hexdigest())]))
        self.assertEqual(self.rows("--bindings", hints)["lint"]["ci"], ["direct"])
        path.write_text("changed")
        self.assertIn("stale binding", self.run_reader("--bindings", hints, fail=True))
        (self.root / "package.json").symlink_to(path)
        self.assertIn("linked input", self.run_reader(fail=True))

    def test_snapshot_is_optional_and_never_live(self):
        report = self.root / "report.json"
        report.write_text(json.dumps(dict(format="seikika-report/v1", portal="adoption", evidence={}, results={
            "check-routes": {}, "gradual-rust": {}, "gradual-javascript": {
                "source:a": dict(level="silver", failing={"converted": None}),
                "source:b": dict(level="bronze", failing={"checked": None, "converted": None})}})))
        reviews = self.root / "states.json"
        reviews.write_text(json.dumps({"invalid": {}, "rubrics": {"ci-adequacy": [
            {"entity": "practice:types", "state": "stale", "verdict": "pass"}]}}))
        rows = self.rows("--baseline", report, "--assessments", reviews)
        self.assertEqual(rows["types"]["adoption"]["passing"], 1)
        self.assertEqual(rows["lint"]["adoption"]["passing"], 2)
        self.assertEqual(rows["types"]["enforcement"], "stale")
        self.assertEqual(rows["lint"]["enforcement"], "unknown")
        report.write_text("{}")
        self.assertIn("unsupported adoption", self.run_reader("--baseline", report, fail=True))
