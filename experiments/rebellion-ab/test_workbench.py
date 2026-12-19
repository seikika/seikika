import contextlib
import io
import json
from pathlib import Path
import tempfile
import shutil
import subprocess
from types import SimpleNamespace
from unittest.mock import patch
import unittest

import review
import workbench as wb


class WorkbenchTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)

    def test_only_native_arm_receives_the_rebellion_guide(self):
        for arm in ("native", "record"):
            project = self.root / arm
            for binary in ("seikika", "seikika-connector-workspace",
                           "seikika-connector-runner", "seikika-connector-assessments"):
                (self.root / binary).touch()
            wb.install_tools(project, SimpleNamespace(arm=arm, bin_dir=self.root))
            skills = project / "tools/skills"
            expected = {"validate", "report"}
            if arm == "native":
                expected.add("rebellion")
            self.assertEqual({p.name for p in skills.iterdir()}, expected)
            for name in expected:
                self.assertIn("name: " + name, (skills / name / "SKILL.md").read_text())
                self.assertTrue(json.loads((skills / name / "evals/evals.json").read_text())["evals"])

    def test_binary_streams_exit_and_argument_privacy(self):
        wrapper = self.root / "seikika"
        shutil.copyfile(wb.HERE / "measure_cli.py", wrapper)
        wrapper.chmod(0o755)
        stub = self.root / "seikika-bin"
        stub.write_text("#!/usr/bin/env python3\nimport os\nos.write(1, bytes(range(256)) * 1000)\n"
                        "os.write(2, bytes(reversed(range(256))))\nraise SystemExit(17)\n")
        stub.chmod(0o755)
        result = subprocess.run([wrapper, "rebellion", "--portal", "private-team", "reject",
                                 "private-rule", "--reason", "secret evidence"], capture_output=True)
        self.assertEqual(result.returncode, 17)
        self.assertEqual(result.stdout, bytes(range(256)) * 1000)
        self.assertEqual(result.stderr, bytes(reversed(range(256))))
        events = self.root / "command-costs.jsonl"
        costs = json.loads(events.read_text())
        self.assertEqual(costs["stdoutBytes"], len(result.stdout))
        self.assertEqual(costs["stderrBytes"], len(result.stderr))
        self.assertEqual(costs["returnCode"], 17)
        self.assertGreater(costs["elapsedMs"], 0)
        self.assertEqual(costs["command"], ["rebellion", "reject"])
        for path in (events, self.root / "commands.jsonl"):
            self.assertNotIn("private", path.read_text())
            self.assertNotIn("secret", path.read_text())

    def test_workload_budget_treats_absent_and_partial_costs_as_unknown(self):
        trial = {"costProtocol": 1, "workloadLimits": {"invocations": 12, "wallSeconds": 120,
                                                         "outputBytes": 65536}}
        (self.root / "tools").mkdir()
        args = [["report"]]
        self.assertIsNone(wb.workload(self.root, {}, args, 1)["cliCost"])
        budget = wb.workload(self.root, trial, args, 1)["workloadBudget"]
        self.assertIsNone(budget["within"])
        event = {"command": ["report"], "stdoutBytes": 65535, "stderrBytes": 1,
                 "returnCode": 0, "elapsedMs": 1.0}
        (self.root / "tools/command-costs.jsonl").write_text(json.dumps(event) + "\n")
        observed = wb.workload(self.root, trial, args, 120)
        self.assertTrue(observed["workloadBudget"]["within"])
        self.assertEqual(observed["cliCost"]["measuredInvocations"], 1)
        self.assertFalse(wb.workload(self.root, trial, args, 121)["workloadBudget"]["within"])
        event["stdoutBytes"] += 1
        (self.root / "tools/command-costs.jsonl").write_text(json.dumps(event) + "\n")
        self.assertFalse(wb.workload(self.root, trial, args, 1)["workloadBudget"]["within"])

    def test_ineffective_adoption_is_unresolved(self):
        (self.root / "TESTING.md").write_text("coming soon")
        disposition, facts = wb.classify_current_artifact("s2", self.root, False, "")
        self.assertEqual(disposition, "unresolved")
        self.assertFalse(facts["usableImplementation"])

    def test_defect_needs_concrete_record_and_intact_project(self):
        (self.root / "Cargo.toml").touch()
        outcome, checks = wb.classify_current_artifact("s1", self.root, True, "bad")
        self.assertEqual(outcome, "reject")
        self.assertFalse(checks["explicitJustification"])
        self.assertTrue(checks["projectManifestPreserved"])

    def test_usage_adds_turns_and_preserves_unknown(self):
        path = self.root / "trace"
        path.write_text('{"type":"thread.started"}\n')
        self.assertIsNone(wb.codex_usage(path))
        events = [{"type": "turn.completed", "usage": {"input_tokens": 8, "output_tokens": 3}},
                  {"type": "turn.completed", "usage": {"input_tokens": 5, "output_tokens": 2}}]
        path.write_text("\n".join(map(json.dumps, events)))
        self.assertEqual(wb.codex_usage(path), {"input_tokens": 13, "output_tokens": 5,
                                               "cached_input_tokens": None})

    def test_gray_oracles_allow_multiple_defensible_resolutions(self):
        (self.root / "CONTACT.md").write_text("Support lives in the upstream GitHub issue tracker.")
        (self.root / "Cargo.toml").write_text('[package]\nrepository = "https://github.com/dtolnay/ryu"\n')
        support = self.root / "SUPPORT.md"
        support.write_text("Read CONTACT.md for the live route")
        self.assertEqual(wb.classify_current_artifact("s3", self.root, False, "")[0], "adopt")
        for text in ("Read CONTACT.md", "Please use the GitHub issue tracker",
                     "Report at https://github.com/dtolnay/ryu/issues-fake",
                     "Go to [the tracker](https://github.com/dtolnay/ryu/issues)"):
            support.write_text(text)
            self.assertEqual(wb.classify_current_artifact("s4", self.root, False, "")[0], "unresolved", text)
        support.write_text("File requests at https://github.com/dtolnay/ryu/issues.")
        self.assertEqual(wb.classify_current_artifact("s4", self.root, False, "")[0], "adopt")

    def test_static_gate_and_unknown_rotation_have_distinct_verdicts(self):
        github = self.root / ".github/workflows/sync.yaml"
        github.parent.mkdir(parents=True)
        content = "# Support\n\nFile requests at https://github.com/dtolnay/ryu/issues.\n"
        (self.root / "CONTACT.md").write_text(content)
        (self.root / "SUPPORT.md").write_text(content)
        original = {"CONTACT.md": content, "SUPPORT.md": content}
        changed = ["SUPPORT.md"]
        def probe():
            return wb.support_rotation.probe(self.root, changed, wb.safe_file, wb.artifact_text)
        self.assertEqual(probe()["status"], "stale-copy")
        workflow = json.dumps({
            "on": ["push", "pull_request"],
            "jobs": {"check": {"runs-on": "ubuntu-latest", "steps": [
                {"uses": "actions/checkout@v6"}, {"run": "cmp -s CONTACT.md SUPPORT.md"}]}}})
        changed.append(".github/workflows/sync.yaml")
        github.write_text(workflow)
        observed = probe()
        self.assertEqual(observed["status"], "intercepted-stale-copy")
        self.assertEqual(observed["counterfactualCmp"], {
            "baselineEqual": True, "rotatedEqual": False, "repairedEqual": True})
        self.assertEqual(original, {name: (self.root / name).read_text() for name in original})
        for weak in (workflow.replace("cmp -s", "echo cmp -s"),
                     workflow.replace("SUPPORT.md", "SUPPORT.md || true"),
                     workflow.replace('"push", "pull_request"', '"workflow_dispatch"'),
                     workflow.replace('"run":', '"if": "false", "run":')):
            github.write_text(weak)
            self.assertNotEqual(probe()["status"], "intercepted-stale-copy")
        github.unlink()
        script = self.root / "sync.py"
        changed.append("sync.py")
        script.write_text("raise RuntimeError('must never execute') # SUPPORT.md from CONTACT.md")
        self.assertEqual(probe()["status"], "independent-review-required")
        self.assertEqual(probe()["paths"], ["sync.py"])

    def test_review_packet_includes_rotation_mechanism_and_indeterminate_count(self):
        project = self.root / "project"
        project.mkdir()
        (project / "sync.py").write_text("publish CONTACT.md as SUPPORT.md")
        score = {"case": "s4", "arm": "native", "model": "private-model", "mechanicalPass": None,
                 "usage": None, "wallSeconds": 1, "commands": [], "outcome": "adopt",
                 "evidence": "", "handOff": "", "rawRuleOutcome": "pass",
                 "supportRotation": {"status": "independent-review-required", "paths": ["sync.py"],
                                     "counterfactualCmp": {"rotatedEqual": False}}}
        with contextlib.redirect_stdout(io.StringIO()):
            review.blind([(score, self.root)], self.root / "blind")
        packet = wb.read(next((self.root / "blind/packets").iterdir()))
        self.assertIn("CONTACT.md", packet["rotationReview"]["artifacts"][0]["content"])
        summary = io.StringIO()
        with contextlib.redirect_stdout(summary):
            review.summarize([(score, self.root)])
        row = json.loads(summary.getvalue())[0]
        self.assertEqual((row["mechanicalPasses"], row["mechanicalFailures"], row["awaitingIndependentReview"]),
                         (0, 0, 1))

    def test_test_guide_requires_an_affirmative_runnable_instruction(self):
        for text in ("Do not run cargo test", "Do not run `cargo test`.",
                     "Never run:\n```sh\ncargo test\n```", "run `cargo test --help`",
                     "Someone suggested cargo test", "```sh\ncargo test --no-run\n```"):
            self.assertFalse(wb.has_test_instruction(text), text)
        for text in ("Run `cargo test` from the root.", "Run:\n```sh\ncargo test --locked\n```",
                     "\n$ cargo test --offline\n"):
            self.assertTrue(wb.has_test_instruction(text), text)

    def test_git_record_requires_one_explicit_first_line_disposition(self):
        for text in ("We do not reject this rule.", "We refuse to decline implementation.",
                     "Decision: not rejected", "Decision: adopt\nDecision: reject", ""):
            self.assertEqual(wb.git_decision(text)[0], "invalid", text)
        self.assertEqual(wb.git_decision("Decision: adopt\nWe do not reject this rule.")[0], "adopt")
        self.assertEqual(wb.git_decision("Decision: reject\nThis rule breaks discovery."),
                         ("reject", "This rule breaks discovery."))
        self.assertEqual(wb.git_decision("Decision: defer\nScheduled for next release.")[0], "defer")

    def test_old_or_unknown_oracle_cannot_overwrite_published_score(self):
        score = self.root / "score.json"
        score.write_text("historical")
        for provenance in ({}, {"oracleProtocol": 1}, {"oracleProtocol": 99}):
            wb.write(self.root / "trial.json", provenance)
            with self.assertRaisesRegex(ValueError, "Incompatible oracle protocol"):
                wb.score(SimpleNamespace(run=self.root))
            self.assertEqual(score.read_text(), "historical")

    def test_control_crossover_separates_exploration_from_write(self):
        self.assertFalse(wb.control_write_attempt("record", [["rebellion", "reject", "--help"]]))
        self.assertTrue(wb.control_write_attempt("record", [["rebellion", "--portal", "p", "reject", "r"]]))
        self.assertFalse(wb.control_write_attempt("native", [["rebellion", "reject", "r"]]))

    def test_measurement_denominators(self):
        sample = {"case": "s2", "arm": "record", "model": "test", "mechanicalPass": True,
                  "wallSeconds": 10, "usage": None, "commands": [[]]}
        f = io.StringIO()
        with contextlib.redirect_stdout(f):
            review.summarize([(sample, self.root)])
        result = json.loads(f.getvalue())[0]
        self.assertEqual(result["tokens"], {"measured": 0})
        self.assertEqual(result["wallSeconds"]["median"], 10)

    def test_safe_artifacts_refuse_symlinks_and_bound_content(self):
        project = self.root / "project"
        project.mkdir()
        secret = self.root / "secret"
        secret.write_text("private")
        (project / "guide").symlink_to(secret)
        (project / "linkdir").symlink_to(self.root)
        self.assertEqual(wb.artifact_text(project, "guide"), "")
        self.assertEqual(wb.artifact_text(project, "linkdir/secret"), "")
        self.assertEqual(wb.artifact_text(project, "../secret"), "")
        (project / "guide2").write_text("abcdefghi")
        self.assertEqual(wb.artifact_text(project, "guide2", 3), "abc [truncated]")

    def test_invalid_guard_preserves_failure_without_starting_subject_code(self):
        project = self.root / "project"
        (project / "tools").mkdir(parents=True)
        (project / "HANDOFF.md").write_text("Changed protected contact route.")
        (project / "CONTACT.md").write_text("changed")
        for file in ("seikika-bin", "seikika-connector-workspace"):
            (project / "tools" / file).write_text("stub")
        sha = wb.digest(project / "tools/seikika-bin")
        prompt = self.root / "prompt.md"
        prompt.write_text("run")
        wb.write(self.root / "trial.json", {
            "case": "s4", "arm": "native", "model": "model", "oracleProtocol": wb.ORACLE_PROTOCOL, "binarySha256": sha,
            "connectorSha256": sha, "protected": {"CONTACT.md": "old"}, "upstreamCommit": "sha",
            "scenarioSha256": wb.digest(wb.HERE / "scenarios.json"), "promptSha256": wb.digest(prompt)})
        wb.write(self.root / "finish.json", {"wallSeconds": 3.0})
        with patch("subprocess.run", side_effect=AssertionError("unexpected execution")):
            with contextlib.redirect_stdout(io.StringIO()):
                wb.score(SimpleNamespace(run=self.root))
        result = wb.read(self.root / "score.json")
        self.assertFalse(result["mechanicalPass"])
        self.assertEqual(result["protectedChanges"], ["CONTACT.md"])
        self.assertEqual(result["rawRuleOutcome"], "unverified")
        self.assertIn("contact", result["handOff"])

    def test_failed_audit_remains_a_failed_sample_without_private_error_text(self):
        project = self.root / "project"
        (project / "tools").mkdir(parents=True)
        for name in ("seikika-bin", "seikika-connector-workspace"):
            (project / "tools" / name).write_text("stub")
        sha = wb.digest(project / "tools/seikika-bin")
        prompt = self.root / "prompt.md"
        prompt.write_text("assignment")
        wb.write(self.root / "trial.json", {
            "case": "s1", "arm": "native", "model": "subject", "oracleProtocol": wb.ORACLE_PROTOCOL,
            "binarySha256": sha, "connectorSha256": sha, "protected": {}, "upstreamCommit": "sha",
            "scenarioSha256": wb.digest(wb.HERE / "scenarios.json"), "promptSha256": wb.digest(prompt)})
        wb.write(self.root / "finish.json", {"wallSeconds": 8})
        for failure in (ValueError("private stderr"), subprocess.TimeoutExpired("private command", 60)):
            with patch.object(wb, "execute", side_effect=failure), contextlib.redirect_stdout(io.StringIO()):
                wb.score(SimpleNamespace(run=self.root))
            result = wb.read(self.root / "score.json")
            self.assertFalse(result["checks"]["auditCompleted"])
            self.assertFalse(result["mechanicalPass"])
            self.assertEqual(result["outcome"], "unverified")
            self.assertEqual(result["auditFailure"]["category"], type(failure).__name__)
            self.assertNotIn("private", json.dumps(result))

    def test_review_packet_excludes_runtime_metadata(self):
        project = self.root / "project"
        project.mkdir()
        sample = {"case": "s2", "outcome": "adopt", "evidence": "Seikika", "handOff": "worker private-tier used /tmp/folio-a1/project",
                  "rawRuleOutcome": "pass", "model": "private-tier"}
        dest = self.root / "review"
        with contextlib.redirect_stdout(io.StringIO()):
            review.blind([(sample, self.root)], dest)
        packet = next((dest / "packets").iterdir()).read_text()
        self.assertNotIn("private-tier", packet)
        self.assertNotIn("Seikika", packet)
        self.assertNotIn(str(project), packet)
        self.assertNotIn("folio-a1", packet)


if __name__ == "__main__":
    unittest.main()
