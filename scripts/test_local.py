"""Offline release selection checks plus a live starter smoke test when a bundle is provided."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import local
import local_perf


class Local(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        root = patch.object(local, "ROOT", self.root)
        root.start()
        self.addCleanup(root.stop)
        self.folder = self.root / "target/local" / local.VERSION

    def install(self, command, *, env, check, stdout=None):
        self.assertEqual(env["SEIKIKA_VERSION"], local.VERSION)
        folder = Path(env["SEIKIKA_BIN"])
        folder.mkdir()
        for name in local.TOOLS:
            tool = folder / name
            tool.write_text(f"#!/bin/sh\necho seikika {local.VERSION}\n")
            tool.chmod(0o755)

    def test_release_is_installed_once_and_selected(self):
        with patch.object(local.subprocess, "run", side_effect=self.install) as run:
            with patch.object(
                local.subprocess,
                "check_output",
                return_value=f"seikika {local.VERSION}",
            ):
                local.main(["setup"])
                local.main(["setup"])
                run.assert_called_once()
        with patch.object(local.subprocess, "call", return_value=0) as call:
            self.assertEqual(local.main([]), 0)
            validate, test = call.call_args_list
            self.assertEqual(
                test.args[0], [self.folder / "seikika", "test", ".seikika"]
            )
            self.assertEqual(local.main(["preview"]), 0)
            report = call.call_args
            self.assertEqual(
                validate.args[0], [self.folder / "seikika", "validate", ".seikika"]
            )
            self.assertIn("--cache", report.args[0])
            self.assertIn("rust-coverage", report.args[0][-1].split(","))
            self.assertIn("maintainer", report.args[0][-1].split(","))
            env = report.kwargs["env"]
            self.assertEqual(env["SEIKIKA_CONNECTORS_DIR"], str(self.folder))
            self.assertEqual(env["PATH"].split(os.pathsep)[0], str(self.folder))
        with patch.object(local.subprocess, "call", return_value=1) as call:
            with self.assertRaisesRegex(SystemExit, "manifest"):
                local.main(["quick"])
            call.assert_called_once()

    def test_missing_release_never_builds_or_falls_back(self):
        with self.assertRaisesRegex(SystemExit, "setup"):
            local.main(["validate", ".seikika"])
        with patch.object(
            local.subprocess,
            "run",
            side_effect=subprocess.CalledProcessError(1, "install"),
        ):
            with self.assertRaises(subprocess.CalledProcessError):
                local.main(["setup"])
        self.assertFalse(self.folder.exists())

    def test_wrong_version_or_incomplete_bundle(self):
        self.install(
            [],
            env={"SEIKIKA_BIN": self.root / "bin", "SEIKIKA_VERSION": local.VERSION},
            check=True,
        )
        with patch.object(
            local.subprocess, "check_output", return_value="seikika 0.19.0"
        ):
            with self.assertRaisesRegex(SystemExit, "Expected"):
                local.verify(self.root / "bin")
        (self.root / "bin/seikika-facts").unlink()
        with self.assertRaisesRegex(SystemExit, "seikika-facts.*Move .* aside"):
            local.verify(self.root / "bin")

    def test_source_and_exit_code(self):
        with self.assertRaisesRegex(SystemExit, "build"):
            local.main(["--source", "validate", ".seikika"])
        folder = self.root / "target/debug"
        folder.mkdir(parents=True)
        (folder / "seikika").touch()
        with patch.object(local.subprocess, "call", return_value=7) as call:
            self.assertEqual(local.main(["--source", "validate", ".seikika"]), 7)
            self.assertEqual(
                call.call_args.args[0], [folder / "seikika", "validate", ".seikika"]
            )

    @unittest.skipUnless(shutil.which("mise"), "requires mise")
    def test_task_build_selection(self):
        env = dict(os.environ, MISE_OFFLINE="1")
        env.pop("CI", None)
        env.pop("SEIKIKA_SOURCE", None)

        def dependencies(task, **overrides):
            info = subprocess.check_output(
                ["mise", "tasks", "info", task, "--json"],
                cwd=local_perf.ROOT,
                env=dict(env, **overrides),
            )
            return json.loads(info)["depends"]

        for task in (
            "seikika:validate",
            "seikika:test",
            "seikika:package:test",
            "seikika:tools",
        ):
            self.assertEqual(dependencies(task), ["setup:seikika"])
            self.assertEqual(dependencies(task, CI="true"), ["build:rust"])
            self.assertEqual(dependencies(task, SEIKIKA_SOURCE="1"), ["build:rust"])
        for task in ("seikika:report", "seikika:report:update", "report:self"):
            self.assertEqual(dependencies(task), ["build:rust"])

    def test_controls(self):
        receipt = json.loads(
            (local_perf.ROOT / "benchmark/local-controls.json").read_text()
        )
        self.assertEqual(local_perf.controls(), receipt)
        self.assertTrue(receipt["complete"])
        for case in ("wrongGrade", "fixture", "missing"):
            self.assertFalse(receipt[case])

    @unittest.skipUnless(os.getenv("LOCAL_TEST_BUNDLE"), "requires CLI and connectors")
    def test_paired_reports(self):
        folder = Path(os.environ["LOCAL_TEST_BUNDLE"]).resolve()
        result = local_perf.measure([folder, folder])
        for case in ("startup", "validate", "report_10", "report_10000"):
            self.assertEqual(len(result["candidate"]["timings"][case]["samples_ms"]), 5)
            self.assertIn("change_pct", result["candidate"]["timings"][case])


if __name__ == "__main__":
    unittest.main()
