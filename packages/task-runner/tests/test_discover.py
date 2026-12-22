"""Exercise the static reader without loading any code from a checkout."""
import json
from pathlib import Path
import runpy
import tempfile
import unittest

READER = runpy.run_path(str(Path(__file__).resolve().parents[1] / "discover.py"))
CHECKS = json.loads((READER["HERE"] / "checks.json").read_text())


class Discovery(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()

    def inventory(self, scripts, bindings=None, rules=None):
        (self.root / "package.json").write_text(json.dumps({"scripts": scripts}))
        return READER["inventory"](self.root, rules or CHECKS, bindings or [])

    def test_new_tool_is_data(self):
        rules = {"format": {"commands": [["ruff", "format"]], "exclude": []}}
        (self.root / "AGENTS.md").write_text("Run `npm run ci` before committing.")
        routes = self.inventory({"ci": "npm run format", "format": "ruff format ."}, rules=rules)
        self.assertEqual(routes[-1]["chain"], ("npm:ci", "npm:format"))
        self.assertEqual(routes[-1]["check"], "format")

    def test_reviewed_evidence_expires(self):
        import hashlib
        path = self.root / "review.js"
        path.write_text("require('node:child_process').execFileSync('tsc')")
        cmd = {"check": "node review.js"}
        binding = {"source": "review.js", "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
                   "argv": ["node", "review.js"], "invokes": ["tsc"]}
        self.assertEqual(self.inventory(cmd)[0]["status"], "unknown")
        self.assertEqual(self.inventory(cmd, [binding])[0]["status"], "reviewed")
        path.write_text("// changed")
        with self.assertRaisesRegex(ValueError, "stale"):
            self.inventory(cmd, [binding])

    def test_broken_cycle_mentions_and_shell(self):
        routes = self.inventory({"a": "npm run b", "b": "npm run a", "c": "npm run missing",
                                 "d": "echo 'example && eslint src'", "e": "$TOOL src"})
        self.assertEqual([r["status"] for r in routes],
                         ["unknown", "unknown", "broken", "unknown", "unknown"])

    def test_ambiguous_callers_do_not_establish_shared_tasks(self):
        path = self.root / ".github/workflows/test.yml"
        path.parent.mkdir(parents=True)
        docs = self.root / "AGENTS.md"
        docs.write_text("Run `npm run lint`.")
        for command in ["echo 'hello' '&&' npm run lint", "cd other && npm run lint",
                        "npm run lint -- --version", "npm run --silent lint",
                        "cat <<EOF\nnpm run lint\nEOF", "npm run lint"]:
            if command == "npm run lint":
                docs.write_text("Do not run `npm run lint`.")
            path.write_text(json.dumps({"jobs": {"ci": {"steps": [{"run": command}]}}}))
            routes = self.inventory({"lint": "eslint src"})
            self.assertFalse(any(row["shared"] for row in READER["summaries"](routes, CHECKS)))
            self.assertFalse(any(row["status"] == "broken" for row in routes))

    def test_linked_file_refused(self):
        (self.root / "AGENTS.md").symlink_to(Path(__file__).resolve())
        with self.assertRaisesRegex(ValueError, "linked"):
            self.inventory({})


if __name__ == "__main__":
    unittest.main()
