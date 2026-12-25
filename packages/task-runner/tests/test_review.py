"""Review evidence, counterexamples and a full advisory cycle in a fresh consumer."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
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
            "python3", "-B", "packages/task-runner/review.py", "--system",
            "--judgments=assessments/ci-adequacy/practice/*.yaml"]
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
        # Exercise the real writer, including its contributor and date edits.
        self.guide.write_text(self.guide.read_text() + " A maintainer note.")
        self.assertEqual(state(), "stale")
        before = self.cli("brief", "system:adoption")["subjectHash"]
        subprocess.run([BIN / "seikika", "assess", "refresh", "practice:lint", "--by", "fixture-reader"],
                       cwd=self.root, check=True, capture_output=True,
                       env={**os.environ, "SEIKIKA_CONNECTORS_DIR": str(BIN)})
        answer = self.root / "assessments/ci-adequacy/practice/lint.yaml"
        self.assertIn("fixture-reader", answer.read_text())
        self.assertEqual(state(), "fresh")
        self.assertEqual(before, self.cli("brief", "system:adoption")["subjectHash"])
        answer.write_text(answer.read_text().replace("Scripted example", "Changed reason"))
        self.assertNotEqual(before, self.cli("brief", "system:adoption")["subjectHash"])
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


class Reopen(unittest.TestCase):
    """Exercise the actual portal command so a broad watch cannot silently return."""

    practices = {"clippy", "lint", "types"}

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        config = yaml.safe_load((ROOT / ".seikika/adequacy/seikika.yaml").read_text())
        cmd = config["connectors"][0]["config"]["jobs"][0]["command"]
        self.command = [sys.executable, "-B", ROOT / cmd[2], self.root, *cmd[3:]]
        self.report = self.root / ".seikika/adoption/results.json"
        self.report.parent.mkdir(parents=True)
        self.js = {"source:scripts/a.mjs": {"level": "silver", "failing": {"converted": None}}}
        self.rust = {"crate:example": {"level": "gold"}}
        self.routes = {"practice:" + name: {"level": "gold"} for name in self.practices}
        self.doc = dict(format="seikika-report/v1", portal="adoption", evidence={}, results={
            "gradual-javascript": self.js, "gradual-rust": self.rust, "check-routes": self.routes})
        self.report.write_text(json.dumps(self.doc))
        self.answer = self.root / ".seikika/adequacy/assessments/ci-adequacy/practice/lint.yaml"
        self.answer.parent.mkdir(parents=True)
        self.answer.write_bytes((ROOT / self.answer.relative_to(self.root)).read_bytes())
        self.before = self.hashes()

    def hashes(self):
        data = subprocess.check_output(self.command, text=True)
        return {r["data"]["name"]: r["data"]["hash"] for r in map(json.loads, data.splitlines())}

    def changed(self, before, expected):
        after = self.hashes()
        self.assertEqual(set(after), self.practices | {"adoption"})
        self.assertEqual({key for key in after if before[key] != after[key]}, expected)
        return after

    def test_rule_partition_matches_package(self):
        cards = yaml.safe_load((PACKAGE / "adoption.yaml").read_text())["scorecards"]
        actual = {card["name"]: tuple({r["name"] for r in card["rules"] if r["level"] == level}
                                      for level in card["levels"]) for card in cards}
        self.assertEqual(actual, REVIEW["LEVELS"])

    def test_baseline(self):
        def check(label, target, key, value, expected):
            with self.subTest(change=label):
                updated = target.copy()
                if value is None:
                    del target[key]
                else:
                    target[key] = value
                self.report.write_text(json.dumps(self.doc))
                target.clear()
                target.update(updated)
                self.changed(self.before, expected | {"adoption"})

        source = "source:scripts/a.mjs"
        self.report.write_text(json.dumps(self.doc, indent=2, sort_keys=True))
        self.changed(self.before, set())
        check("type debt", self.js, source,
              dict(level="bronze", failing={"checked": None, "converted": None, "types-clean": 0}), {"types"})
        check("conversion", self.js, source, dict(level="gold"), {"types"})
        check("lint", self.js, source, dict(level="none", failing={"lint-clean": 1, "converted": None}), {"lint"})
        check("missing module", self.js, source, None, {"lint", "types"})
        check("lost crate", self.rust, "crate:example", None, {"clippy"})
        check("new crate", self.rust, "crate:other", dict(level="gold"), {"clippy"})
        check("rust", self.rust, "crate:example", dict(level="none", failing={"clean": 1}), {"clippy"})
        for name in self.practices:
            check("route " + name, self.routes, "practice:" + name, None, {name})
        check("unknown card", self.doc["results"], "other", {}, self.practices)
        check("unknown rule", self.js, source, dict(level="gold", failing={"new": 1}), self.practices)
        check("level drift", self.js, source, dict(level="bronze", failing={"converted": None}), self.practices)
        check("unexpected evidence", self.doc, "evidence", {"new": 1}, self.practices)

    def test_evidence_belongs_to_a_failure(self):
        source = "source:scripts/a.mjs"
        self.js[source] = dict(level="none", failing={"lint-clean": 1, "types-clean": 1, "converted": None})
        details = {"lint-clean": ["unused"], "types-clean": ["missing"]}
        self.doc["evidence"] = {"gradual-javascript": {source: details}}
        self.report.write_text(json.dumps(self.doc))
        before = self.hashes()
        details["types-clean"] = ["assignment"]
        self.report.write_text(json.dumps(self.doc))
        typed = self.changed(before, {"types", "adoption"})
        details["lint-clean"] = ["ignored"]
        self.report.write_text(json.dumps(self.doc))
        linted = self.changed(typed, {"lint", "adoption"})
        details["unknown"] = ["orphan"]
        self.report.write_text(json.dumps(self.doc))
        self.changed(linted, self.practices | {"adoption"})

    def test_incomplete_inputs(self):
        for raw in ["{", '{"results": {}, "results": {}}', "NaN", "Infinity", "-Infinity"]:
            self.report.write_text(raw)
            with self.assertRaises(subprocess.CalledProcessError):
                subprocess.check_output(self.command, stderr=subprocess.PIPE)
        self.report.unlink()
        with self.assertRaises(subprocess.CalledProcessError):
            subprocess.check_output(self.command, stderr=subprocess.PIPE)
        self.report.symlink_to(self.answer)
        with self.assertRaises(subprocess.CalledProcessError):
            subprocess.check_output(self.command, stderr=subprocess.PIPE)

    def test_judgment(self):
        # Same four bookkeeping fields as seikika_connect::assessment::hash.
        doc = yaml.safe_load(self.answer.read_text())
        doc.update(at="2027-01-01T00:00:00Z", contributors=["reviewer"],
                   subjectHash="a" * 12, rubricHash="b" * 64)
        self.answer.write_text(yaml.safe_dump(doc))
        self.changed(self.before, set())
        decision = doc["verdicts"][0]
        for obj, field in [(decision, "reason"), (decision, "verdict"), (decision["quotes"][0], "text"),
                           (doc["assessor"], "name"), (decision, "since")]:
            with self.subTest(field=field):
                original = obj.copy()
                obj[field] = "changed"
                self.answer.write_text(yaml.safe_dump(doc))
                self.changed(self.before, {"adoption"})
                obj.clear()
                obj.update(original)
        self.answer.unlink()
        self.changed(self.before, {"adoption"})

    def test_shared_workflow(self):
        path = self.root / ".github/workflows/ci.yml"
        path.parent.mkdir(parents=True)
        previous = self.before
        for event, command in [("pull_request", "mise run check:adoption"),
                               ("workflow_dispatch", "mise run check:adoption"),
                               ("workflow_dispatch", "mise run check:adoption || true"),
                               ("workflow_dispatch", "node unknown.js")]:
            path.write_text(yaml.safe_dump({"on": event, "jobs": {"ci": {"steps": [{"run": command}]}}}))
            previous = self.changed(previous, self.practices | {"adoption"})

    def test_study_results_reopen_only_the_system(self):
        log = self.root / "docs/research-log/2026-12-25-repo-first.md"
        log.parent.mkdir(parents=True)
        for wording in ("Next try", "Consider trying"):
            log.write_text(wording)
            self.changed(self.before, set())
        result = self.root / "experiments/repo-first/RESULTS.md"
        result.parent.mkdir(parents=True)
        result.write_text("new evidence")
        previous = self.changed(self.before, {"adoption"})
        result.write_text("revised evidence")
        self.changed(previous, {"adoption"})

    def test_cargo_config_changes_reopen_clippy(self):
        folder = self.root / ".cargo"
        folder.mkdir()
        for filename in ("config", "config.toml"):
            path = folder / filename
            path.write_text('[alias]\nverify="clippy --tests"')
            previous = self.changed(self.before, {"clippy", "adoption"})
            path.write_text('[alias]\nverify="clippy --lib"')
            after = self.changed(previous, {"clippy", "adoption"})
            path.unlink()
            self.changed(after, {"clippy", "adoption"})

    def test_standalone_review_tracks_alias_targets(self):
        def hashes():
            return {row["data"]["name"]: row["data"]["hash"] for row in REVIEW["records"](self.root)}

        path = self.root / ".cargo/config.toml"
        path.parent.mkdir()
        path.write_text('[alias]\nverify = "clippy --tests"')
        before = hashes()
        path.write_text('[alias]\nverify = "clippy --lib"')
        after = hashes()
        self.assertEqual({key for key in before if before[key] != after[key]}, {"clippy"})

    def test_population_and_scope(self):
        scripts = self.root / "scripts"
        scripts.mkdir()
        (scripts / "types.d.mts").touch()
        self.changed(self.before, set())
        module = scripts / "b.mts"
        module.touch()
        enrolled = self.changed(self.before, {"lint", "types", "adoption"})
        module.write_text("export const b = 1;")
        self.changed(enrolled, set())
        (scripts / "tsconfig.checks.json").write_text("{}")
        project = self.changed(enrolled, {"types", "adoption"})
        (scripts / "eslint.checks.mjs").write_text("export default [];")
        policy = self.changed(project, {"lint", "types", "adoption"})
        (self.root / "Cargo.toml").touch()
        cargo = self.changed(policy, {"clippy", "adoption"})
        (self.root / ".seikika/adoption/seikika.yaml").touch()
        self.changed(cargo, self.practices | {"adoption"})


if __name__ == "__main__":
    unittest.main()
