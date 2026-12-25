"""Check the actual portal against a tiny trusted project, without touching its baseline."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[3]
PACKAGE = ROOT / "packages/task-runner"
BIN = ROOT / "target/debug"


class Adoption(unittest.TestCase):
    def test_regressions(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        portal = root / ".seikika/adoption"
        portal.mkdir(parents=True)
        package = root / "packages/task-runner"
        package.mkdir(parents=True)
        for name in ("adoption.yaml", "clippy.py", "discover.py", "list-tasks.py",
                     "javascript.mjs", "checks.json"):
            shutil.copyfile(PACKAGE / name, package / name)
        config = yaml.safe_load((ROOT / ".seikika/adoption/seikika.yaml").read_text())
        jobs = config["connectors"][0]["config"]["jobs"]
        job = next(item for item in jobs if item["name"] == "javascript")
        job["command"][2:] = ["tsconfig.json", "lint.mjs", "first.js", "second.js"]
        (portal / "seikika.yaml").write_text(yaml.safe_dump(config))
        (root / "node_modules").symlink_to(ROOT / "node_modules")
        (root / "package.json").write_text(json.dumps({"scripts": {"check": "tsc --noEmit"}}))
        (root / "AGENTS.md").write_text("Run `npm run check`.")
        workflow = root / ".github/workflows/ci.yml"
        workflow.parent.mkdir(parents=True)
        workflow.write_text("jobs: {ci: {steps: [{run: npm run check}]}}")
        project = root / "tsconfig.json"
        options = {"allowJs": True, "checkJs": True, "noEmit": True, "types": [],
                   "target": "ES2022", "module": "NodeNext"}
        project.write_text(json.dumps({"compilerOptions": options, "include": ["*.js"]}))
        lint = root / "lint.mjs"
        rules = "{rules:{'no-unused-vars':'error'}}"
        lint.write_text("export default [" + rules + "]")
        (root / "first.js").write_text("export const number = 1;")
        (root / "second.js").write_text("export const other = 2;")
        (root / "Cargo.toml").write_text('[package]\nname="demo"\nversion="0.1.0"\nedition="2021"')
        lib = root / "src/lib.rs"
        lib.parent.mkdir()
        lib.write_text("pub fn empty(s: &str) -> bool { s.is_empty() }")
        subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=root, check=True)

        def report(expected, update=False):
            cmd = [BIN / "seikika", "report", ".seikika/adoption",
                   "--baseline", ".seikika/adoption/results.json"]
            cmd += ["--update"] if update else ["--ci", "--fail-on-unknown"]
            result = subprocess.run(cmd, cwd=root, capture_output=True, text=True,
                                    env={**os.environ, "SEIKIKA_CONNECTORS_DIR": str(BIN)})
            self.assertEqual(result.returncode, expected, result.stdout + result.stderr)

        report(0, update=True)
        report(0)
        project.write_text(json.dumps({"compilerOptions": options, "include": ["first.js"]}))
        report(1)
        (root / "first.js").write_text("import './second.js'; export const number = 1;")
        report(0)
        lint.write_text("export default [{ignores:['second.js']}," + rules + "]")
        report(1)
        lint.write_text("export default [" + rules + "]")
        workflow.write_text("jobs: {ci: {steps: [{run: npm run absent}]}}")
        report(1)
        workflow.write_text("jobs: {ci: {steps: [{run: npm run check}]}}")
        lib.write_text("pub fn empty(s: &str) -> bool { s.len() == 0 }")
        report(1)
        project.write_text("{")
        report(2)


if __name__ == "__main__":
    unittest.main()
