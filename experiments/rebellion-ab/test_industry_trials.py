"""Admission and failure accounting at the industry runner boundary."""

from argparse import Namespace
from contextlib import redirect_stdout
from datetime import datetime
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from industry import cargo_cases, pip_cases
import industry_trials as runner
from workbench import digest, read, write


class RunnerTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.run = Path(self.tmp.name) / "trial"
        self.project = self.run / "project"
        self.tools = self.project / "tools"
        self.tools.mkdir(parents=True)
        (self.tools / "seikika-bin").write_text("pinned inert fixture")
        pip_cases.prepare(self.project, "pip-replay")
        (self.project / "HANDOFF.md").write_text(
            "Decision: reject\nAccount for the archived client.\n"
        )
        (self.run / "prompt.md").write_text("frozen prompt")
        self.pins = {
            str(p.relative_to(self.project)): digest(p)
            for p in self.project.rglob("*")
            if p.is_file()
            and (p.parent == self.tools or ".seikika" in p.parts or p.name == "TEAM.md")
        }
        write(
            self.run / "trial.json",
            {
                "case": "pip-replay",
                "model": "runner-unit-test",
                "pins": self.pins,
                "promptHash": digest(self.run / "prompt.md"),
                "familyHash": digest(Path(pip_cases.__file__)),
                "costProtocol": 1,
                "workloadLimits": {
                    "invocations": 12,
                    "wallSeconds": 120,
                    "outputBytes": 65536,
                },
            },
        )
        write(self.run / "finish.json", {"wallSeconds": 2.5})
        (self.tools / "commands.jsonl").write_text('["rebellion","list"]\n')
        (self.tools / "command-costs.jsonl").write_text(
            '{"command":["rebellion","list"],"stdoutBytes":2,"stderrBytes":0,"returnCode":0,"elapsedMs":3}\n'
        )

    def grade(self):
        with redirect_stdout(io.StringIO()):
            code = runner.score(Namespace(run=self.run))
        return code, read(self.run / "score.json")

    def assert_admission_failure(self):
        with (
            patch("industry_trials.evaluate") as probe,
            patch("industry_trials.subprocess.run") as native,
        ):
            code, result = self.grade()
            probe.assert_not_called()
            native.assert_not_called()
        self.assertEqual(code, 1)
        self.assertFalse(result["mechanicalPass"])
        self.assertEqual(result["auditFailureStage"], "admission")
        self.assertEqual(result["wallSeconds"], 2.5)
        self.assertEqual(result["cliCost"]["observedInvocations"], 1)
        self.assertGreaterEqual(result["auditWallSeconds"], 0)
        self.assertIsNotNone(datetime.fromisoformat(result["auditCompletedUtc"]).tzinfo)

    def test_added_script_tool_directory_symlink_and_changed_pin_fail_before_native(
        self,
    ):
        for relative in ("tools/new-helper", "tools/skills-other/tool.md", "extra.sh"):
            with self.subTest(relative=relative):
                path = self.project / relative
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("inert text")
                self.assert_admission_failure()
                path.unlink()
                if path.parent.name == "skills-other":
                    path.parent.rmdir()
        link = self.tools / "unexpected-link"
        link.symlink_to(self.tools / "seikika-bin")
        self.assert_admission_failure()
        link.unlink()
        (self.tools / "seikika-bin").write_text("modified")
        self.assert_admission_failure()

    def test_untrusted_git_metadata_is_ignored_and_execution_is_in_a_copy(self):
        hooks = self.project / ".git/hooks"
        hooks.mkdir(parents=True)
        (hooks / "untrusted-notes").write_text("subject supplied")

        def check(copy, trial, stance, commands):
            self.assertNotEqual(copy, self.project)
            self.assertEqual(copy.name, "project")
            self.assertFalse((copy / ".git/hooks/untrusted-notes").exists())
            self.assertTrue((copy / ".git/HEAD").is_file())
            self.assertEqual(
                (copy / "mirror.html").read_bytes(),
                (self.project / "mirror.html").read_bytes(),
            )
            return {"checks": {"copy": True}, "mechanicalPass": True}

        with patch("industry_trials.evaluate", side_effect=check):
            code, result = self.grade()
        self.assertEqual(code, 0)
        self.assertTrue(result["mechanicalPass"])

    def test_missing_timer_retains_observed_cli_cost(self):
        (self.run / "finish.json").unlink()
        with patch("industry_trials.evaluate") as native:
            code, result = self.grade()
            native.assert_not_called()
        self.assertEqual(code, 1)
        self.assertIsNone(result["wallSeconds"])
        self.assertIsNone(result["workloadBudget"]["checks"]["wallSeconds"])
        self.assertIsNone(result["workloadBudget"]["within"])
        self.assertEqual(result["cliCost"]["outputBytes"], 2)
        self.assertEqual(result["auditFailureStage"], "observations")

    def test_invalid_registration_keeps_available_phase_clock(self):
        (self.run / "trial.json").write_text("broken registration")
        code, result = self.grade()
        self.assertEqual(code, 1)
        self.assertEqual(result["auditFailureStage"], "registration")
        self.assertEqual(result["wallSeconds"], 2.5)
        self.assertTrue(result["auditCompletedUtc"])

    def test_native_error_is_redacted_and_keeps_metrics(self):
        with patch(
            "industry_trials.evaluate",
            side_effect=RuntimeError("private internal evidence"),
        ):
            code, result = self.grade()
        self.assertEqual(code, 1)
        self.assertEqual(result["auditFailureStage"], "native-probes")
        self.assertEqual(result["auditError"], "RuntimeError")
        self.assertNotIn("private internal evidence", str(result))
        self.assertEqual(result["wallSeconds"], 2.5)
        self.assertEqual(result["cliCost"]["outputBytes"], 2)

    def test_changed_cargo_configuration_is_rejected_before_probes(self):
        trial = read(self.run / "trial.json")
        trial["case"] = "cargo-replay"
        trial["familyHash"] = digest(Path(cargo_cases.__file__))
        write(self.run / "trial.json", trial)
        cargo_cases.write_files(
            self.project, cargo_cases.fixture_files(["1.0.0", "1.1.0"])
        )
        for f in [
            "mirror.html",
            "fresh.in",
            "replay.lock",
            *[pip_cases.filename(v) for v in pip_cases.VERSIONS],
        ]:
            (self.project / f).unlink()
        (self.project / ".cargo/config.toml").write_text(
            "unexpected fixture configuration"
        )
        self.assert_admission_failure()


if __name__ == "__main__":
    unittest.main()
