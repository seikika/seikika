"""Verify starter file ownership, failure cleanup and the generated reader."""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from _scaffold import _init


class StarterTests(unittest.TestCase):
    def test_source_starter_creates_a_runnable_reader(self):
        with tempfile.TemporaryDirectory() as work:
            destination = Path(work) / "my connector"
            source = Path(__file__).resolve().parents[1]
            env = {**os.environ, "PYTHONPATH": str(source)}
            subprocess.run(
                [sys.executable, "-m", "seikika_connector", "init", str(destination)],
                env=env,
                capture_output=True,
                check=True,
                cwd=work,
            )
            self.assertEqual(
                {p.name for p in destination.iterdir()},
                {"connector.py", "seikika.yaml"},
            )
            reader = subprocess.run(
                [sys.executable, "connector.py"],
                env=env,
                input=b"",
                capture_output=True,
                check=True,
                cwd=destination,
            )
            self.assertEqual(json.loads(reader.stdout)["connector"], "example")

    def test_existing_destination_is_left_intact(self):
        with tempfile.TemporaryDirectory() as work:
            directory = Path(work)
            for name in ("file", "empty-directory", "occupied-directory"):
                path = directory / name
                if name == "file":
                    path.write_text("file")
                else:
                    path.mkdir()
                if name == "occupied-directory":
                    (path / "connector.py").write_text("keep")
                with self.assertRaises(FileExistsError):
                    _init(path)
            self.assertEqual((directory / "file").read_text(), "file")
            self.assertEqual(list((directory / "empty-directory").iterdir()), [])
            self.assertEqual(
                (directory / "occupied-directory/connector.py").read_text(), "keep"
            )

    def test_partial_write_leaves_destination_available_for_retry(self):
        with tempfile.TemporaryDirectory() as work:
            destination = Path(work) / "reader"
            original = Path.open

            def fail_second_write(path, *args, **kwargs):
                if path == destination / "seikika.yaml":
                    raise OSError("disk full")
                return original(path, *args, **kwargs)

            with (
                patch.object(Path, "open", fail_second_write),
                self.assertRaises(OSError),
            ):
                _init(destination)
            self.assertFalse(destination.exists())
            _init(destination)
            self.assertTrue((destination / "seikika.yaml").is_file())
