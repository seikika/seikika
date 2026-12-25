"""Review evidence, counterexamples and a full advisory cycle in a fresh consumer."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[3]
PACKAGE = ROOT / "packages/task-runner"
BIN = ROOT / "target/debug"
REVIEW = runpy.run_path(str(PACKAGE / "review.py"))


class Consumer(unittest.TestCase):

    def test_future_module(self):
        adapter = PACKAGE / "javascript.mjs"
        # Resolve ESLint and TypeScript from the consumer, as in check:adoption.
        (self.root / "node_modules").symlink_to(ROOT / "node_modules", target_is_directory=True)
        scripts = self.root / "scripts"
        scripts.mkdir()
        (scripts / "ok.mjs").write_text("export const ok = 1;")
        (scripts / "ignored.d.mts").write_text("export declare const x: string;")
        (self.root / "tsconfig.json").write_text(json.dumps({
            "compilerOptions": {"checkJs": True, "allowJs": True, "noEmit": True,
                                "skipLibCheck": True, "types": []},
            "include": ["scripts/ok.mjs"]}))
        (self.root / "lint.mjs").write_text(
            "export default [{files:['scripts/ok.mjs'], rules:{'no-unused-vars':'error'}}]")

        def run(*args):
            out = subprocess.check_output(["node", adapter, "tsconfig.json", "lint.mjs",
                                           *args, "--modules", "scripts"], cwd=self.root,
                                          text=True, stderr=subprocess.PIPE)
            return {row["data"]["path"]: row["data"] for row in map(json.loads, out.splitlines())}

        before = run()
        self.assertEqual(list(before), ["scripts/ok.mjs"])
        self.assertTrue(before["scripts/ok.mjs"]["lintClean"])
        self.assertTrue(before["scripts/ok.mjs"]["typesClean"])
        (scripts / "new.mjs").write_text("const unused = 1;")
        new = run()["scripts/new.mjs"]
        self.assertFalse(new["checked"])
        self.assertFalse(new["linted"])

        project = self.root / "tsconfig.json"
        config = json.loads(project.read_text())
        config["include"].append("scripts/test.mts")
        (scripts / "test.mts").write_text("export const test: string = undefined;")
        for override in ({"strict": False}, {"strict": True, "strictNullChecks": False}):
            config["compilerOptions"].update(override)
            project.write_text(json.dumps(config))
            with self.assertRaises(subprocess.CalledProcessError) as failed:
                run("--require-strict")
            self.assertIn("Expected strict TypeScript", failed.exception.stderr)
        self.assertTrue(run()["scripts/test.mts"]["typesClean"])
        del config["compilerOptions"]["strictNullChecks"]
        project.write_text(json.dumps(config))
        self.assertIn("TS2322", run("--require-strict")["scripts/test.mts"]["errors"])

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.guide = self.root / "AGENTS.md"
        self.guide.write_text("Use `npm run lint`.\n")
        (self.root / "package.json").write_text('{"scripts":{"lint":"eslint src"}}')
        self.workflow = self.root / ".github/workflows/ci.yml"
        self.workflow.parent.mkdir(parents=True)
        self.write()

    def write(self, trigger="pull_request", command="npm run lint", job=None, step=None):
        obj = {"runs-on": "ubuntu-latest", "steps": [{"run": command, **(step or {})}]}
        self.workflow.write_text(yaml.safe_dump({"on": trigger, "jobs": {"ci": {**obj, **(job or {})}}}))

    def lint(self, **kwargs):
        return next(r["data"] for r in REVIEW["records"](self.root, **kwargs)
                    if r["data"]["name"] == "lint")

    def test_distinguish_declarations(self):
        for trigger, job, step, label in [
            ("pull_request", None, None, "pr-declared, continue-on-error=default"),
            ("workflow_dispatch", None, None, "manual"),
            ("push", None, None, "no-direct-pr"),
            ({"pull_request": {"types": ["closed"]}}, None, None, "no-direct-pr"),
            ({"pull_request": {"paths": ["a"]}}, None, None, "conditional"),
            ("pull_request", {"if": False}, None, "disabled"),
            ("pull_request", None, {"if": "${{ false }}"}, "disabled"),
            ("pull_request", {"needs": "other"}, None, "conditional"),
            ("pull_request", None, {"if": "env.CHECK"}, "conditional"),
            ("pull_request", {"continue-on-error": True}, None, "continue-on-error=allowed"),
            ("pull_request", None, {"continue-on-error": "${{ matrix.preview }}"}, "continue-on-error=unknown"),
        ]:
            with self.subTest(label=label):
                self.write(trigger, job=job, step=step)
                self.assertIn(label, " ".join(self.lint()["routes"]))

    def test_unresolved_is_not_absent(self):
        self.write(command="node lint.js")
        row = self.lint()
        self.assertTrue(row["unresolved"])
        self.assertTrue(row["leads"])
        self.assertFalse(any(x.startswith("ci ") for x in row["routes"]))
        self.workflow.unlink()
        absent = self.lint()
        self.assertFalse(absent["workflows"] or absent["unresolved"])
        self.assertNotEqual(row["hash"], absent["hash"])

    def test_focus_does_not_hide_a_change(self):
        self.write(step={"run": "node lint.js"})
        doc = yaml.safe_load(self.workflow.read_text())
        steps = doc["jobs"]["ci"]["steps"]
        steps.extend({"run": f"node wrapper-{i}.js"} for i in range(8))
        self.workflow.write_text(yaml.safe_dump(doc))
        brief, full = self.lint(), self.lint(full=True)
        self.assertEqual(brief["hash"], full["hash"])
        self.assertLess(len(brief["unresolved"]), len(full["unresolved"]))
        steps[-1]["run"] = "node changed.js"
        self.workflow.write_text(yaml.safe_dump(doc))
        self.assertNotEqual(brief["hash"], self.lint()["hash"])

    def test_reviewed_wrapper_expires(self):
        self.write(command="node lint.js")
        source = self.root / "lint.js"
        source.write_text("example")
        hint = dict(source="lint.js", argv=["node", "lint.js"], invokes=["eslint", "src"],
                    sha256=hashlib.sha256(source.read_bytes()).hexdigest())
        (self.root / "hints.json").write_text(json.dumps([hint]))
        self.assertIn("[reviewed]", " ".join(self.lint(bindings="hints.json")["routes"]))
        source.write_text("changed")
        with self.assertRaisesRegex(ValueError, "stale binding"):
            self.lint(bindings="hints.json")

    def test_population_and_evidence(self):
        def version():
            return self.lint(watch=["lint=policy.json"], members=["lint=*.mjs"])["hash"]

        before = version()
        code = self.root / "new.mjs"
        code.touch()
        enrolled = version()
        self.assertNotEqual(before, enrolled)
        code.write_text("changed")
        self.assertEqual(enrolled, version())
        (self.root / "policy.json").write_text("{}")
        self.assertNotEqual(enrolled, version())
        with self.assertRaises(ValueError):
            self.lint(watch=["lint=../other"])
        (self.root / "linked").symlink_to(self.guide)
        with self.assertRaises(ValueError):
            self.lint(watch=["lint=linked"])

    def cli(self, *args):
        proc = subprocess.run([BIN / "seikika", "assess", *args, "-o", "json"],
                              cwd=self.root, text=True, capture_output=True,
                              env={**os.environ, "SEIKIKA_CONNECTORS_DIR": str(BIN)})
        self.assertEqual(proc.returncode, 0, proc.stderr + proc.stdout)
        return json.loads(proc.stdout)

    def test_assessment_cycle(self):
        subprocess.run(["git", "init", "-q"], cwd=self.root, check=True)
        # Only copy the fitting and rubric. The consumer decides what to watch.
        folder = self.root / "packages/task-runner"
        folder.mkdir(parents=True)
        for name in ("review.yaml", "review.py", "checks.json", "discover.py", "list-tasks.py"):
            shutil.copyfile(PACKAGE / name, folder / name)
        config = yaml.safe_load((ROOT / ".seikika/adequacy/seikika.yaml").read_text())
        config["include"] = ["packages/task-runner/review.yaml"]
        config["connectors"][0]["config"]["jobs"][0]["command"] = [
            "python3", "-B", "packages/task-runner/review.py", "--system"]
        (self.root / "seikika.yaml").write_text(yaml.safe_dump(config))
        self.write("workflow_dispatch")

        def state():
            data = self.cli("check", "--entity", "practice:lint")
            self.assertFalse(data["invalid"])
            return data["rubrics"]["ci-adequacy"][0]["state"]

        def assess(eligible, actionable):
            # Scripted judgments exercise bookkeeping, never grade the reader's opinion.
            brief = self.cli("brief", "practice:lint")
            self.assertIn("manual" if eligible == "fail" else "pr-declared", str(brief["facts"]["routes"]))
            record = yaml.safe_load(brief["template"])
            record.update(assessor=dict(kind="agent", name="fixture", model="scripted"),
                          at="2026-01-01T00:00:00Z")
            for v in record["verdicts"]:
                status = {"eligible": eligible, "actionable": actionable,
                          "enforced": "unsure"}.get(v["criterion"], "pass")
                if status == "pass":
                    v.pop("since", None)
                source, text = {
                    "eligible": (".github/workflows/ci.yml", "workflow_dispatch" if
                                 eligible == "fail" else "pull_request"),
                    "actionable": ("AGENTS.md", "npm run lint"),
                    "enforced": (".github/workflows/ci.yml", "run: npm run lint"),
                }.get(v["criterion"], ("package.json", "eslint src"))
                lines = (self.root / source).read_text().splitlines()
                number = next(i for i, line in enumerate(lines, 1) if text in line)
                v.update(verdict=status, reason="Scripted example for " + v["criterion"],
                         quotes=[dict(path=source, line=number, text=text)])
            path = self.root / brief["file"]
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_text(yaml.safe_dump(record))
            self.assertEqual(state(), "fresh")
            findings = self.cli("findings")
            self.assertIn("#enforced", str(findings))
            self.assertEqual("#eligible" in str(findings), eligible == "fail")
            self.assertEqual("#actionable" in str(findings), actionable == "fail")

        self.assertEqual(state(), "missing")
        assess("fail", "fail")
        (self.root / "notes.txt").touch()
        self.assertEqual(state(), "fresh")
        self.write()
        self.assertEqual(state(), "stale")
        assess("pass", "fail")
        self.guide.write_text("For src changes run `npm run lint`. Fix violations and rerun.")
        self.assertEqual(state(), "stale")
        assess("pass", "pass")
        rubric = folder / "review.yaml"
        rubric.write_text(rubric.read_text().replace("revision: 1", "revision: 2", 1))
        self.assertEqual(state(), "stale")

    def test_maintainer_exceptions(self):
        # This policy belongs to Seikika. A consumer can choose another ESLint config.
        (self.root / "node_modules").symlink_to(ROOT / "node_modules", target_is_directory=True)
        scripts = self.root / "scripts"
        scripts.mkdir()
        shutil.copyfile(ROOT / "scripts/eslint.checks.mjs", scripts / "eslint.checks.mjs")
        examples = {
            "clean.mjs": "export const demo = 1;",
            "negative.mts": "// @ts-expect-error: exercise an invalid value\nexport const demo: string = undefined;",
            "hidden.mts": "/* eslint-disable */\n// @ts-ignore\nconst demo: string = undefined;",
            "ignored.mjs": "// @ts-nocheck\nexport const demo = 1;",
            "disabled.mjs": "/* eslint-disable */\nconst unused = 1;",
        }
        for name, text in examples.items():
            (scripts / name).write_text(text)
        result = subprocess.run([ROOT / "node_modules/.bin/eslint", "--config", "scripts/eslint.checks.mjs",
                                 "--format", "json", *["scripts/" + k for k in examples]],
                                cwd=self.root, text=True, capture_output=True)
        self.assertEqual(result.returncode, 1, result.stderr)
        rules = {Path(row["filePath"]).name: {msg["ruleId"] for msg in row["messages"]}
                 for row in json.loads(result.stdout)}
        self.assertEqual(set(rules), set(examples))
        self.assertEqual(rules["clean.mjs"], set())
        self.assertEqual(rules["negative.mts"], set())
        self.assertIn("@typescript-eslint/ban-ts-comment", rules["ignored.mjs"])
        self.assertIn("@typescript-eslint/ban-ts-comment", rules["hidden.mts"])
        self.assertIn("@typescript-eslint/no-unused-vars", rules["hidden.mts"])
        self.assertIn("no-unused-vars", rules["disabled.mjs"])


if __name__ == "__main__":
    unittest.main()
