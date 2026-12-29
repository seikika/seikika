#!/usr/bin/env python3
"""Tests for clean-target.py: it keeps the newest of each output and every library."""

import importlib.util
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SPEC = importlib.util.spec_from_file_location(
    "clean_target", Path(__file__).resolve().parent / "clean-target.py"
)
clean_target = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(clean_target)


def touch(path: Path, mtime: int, executable: bool = False, data: bytes = b"x") -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    if executable:
        path.chmod(0o755)
    os.utime(path, (mtime, mtime))
    return path


class CleanTargetTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.target = Path(self.tmp.name) / "target"
        deps = self.target / "debug" / "deps"
        self.old = touch(deps / "ratchet-0123456789abcdef", 100, True, b"old test binary")
        self.new = touch(deps / "ratchet-fedcba9876543210", 200, True)
        self.only = touch(deps / "serve-00000000aaaaaaaa", 100, True)
        self.rlib_old = touch(deps / "libserde-0123456789abcdef.rlib", 100)
        self.rlib_new = touch(deps / "libserde-fedcba9876543210.rlib", 200)
        self.data = touch(deps / "notes-0123456789abcdef", 100)  # not executable
        inc = self.target / "debug" / "incremental"
        self.inc_old = touch(inc / "seikika_cli-1abc2def3ghi4" / "s-a" / "dep-graph.bin", 100).parents[1]
        self.inc_new = touch(inc / "seikika_cli-9xyz8wvu7tsr6" / "s-b" / "dep-graph.bin", 200).parents[1]
        os.utime(self.inc_old, (100, 100))
        os.utime(self.inc_new, (200, 200))
        wasm = self.target / "wasm32-unknown-unknown" / "wasm" / "deps"
        self.wasm_old = touch(wasm / "probe-0123456789abcdef", 100, True)
        self.wasm_new = touch(wasm / "probe-fedcba9876543210", 200, True)

    def tearDown(self):
        self.tmp.cleanup()

    def test_only_older_executables_and_sessions_are_candidates(self):
        found = set(clean_target.candidates(self.target))
        self.assertEqual(found, {self.old, self.inc_old, self.wasm_old})

    def test_dry_run_deletes_nothing(self):
        self.assertEqual(clean_target.main(["--dry-run", str(self.target)]), 0)
        self.assertTrue(self.old.exists())
        self.assertTrue(self.inc_old.exists())

    def test_cleaning_keeps_the_newest_and_every_library(self):
        self.assertEqual(clean_target.main([str(self.target)]), 0)
        for gone in (self.old, self.inc_old, self.wasm_old):
            self.assertFalse(gone.exists(), gone)
        for kept in (self.new, self.only, self.rlib_old, self.rlib_new, self.data, self.inc_new, self.wasm_new):
            self.assertTrue(kept.exists(), kept)

    def when_low(self, *free: float, cargo: bool = False) -> int:
        with mock.patch.object(clean_target, "free_gb", side_effect=free), \
                mock.patch.object(clean_target, "cargo_runs", return_value=cargo):
            return clean_target.main(["--when-low", str(self.target)])

    def test_a_build_with_room_removes_nothing(self):
        self.assertEqual(self.when_low(10), 0)
        self.assertTrue(self.old.exists())

    def test_a_nearly_full_disk_is_cleaned_before_a_build(self):
        self.assertEqual(self.when_low(4, 9), 0)
        self.assertFalse(self.old.exists())
        self.assertTrue(self.new.exists())

    def test_a_build_stops_when_cleaning_frees_too_little(self):
        self.assertEqual(self.when_low(1, 1.5), 1)

    def test_nothing_is_removed_under_a_running_cargo(self):
        self.assertEqual(self.when_low(4, 4, cargo=True), 0)
        self.assertTrue(self.old.exists())

    def test_cargo_is_found_among_the_processes(self):
        for listed, runs in [("sh\ncargo-thing\n", False), ("/opt/bin/cargo\nsh\n", True)]:
            with mock.patch.object(clean_target.subprocess, "run", return_value=mock.Mock(stdout=listed)):
                self.assertEqual(clean_target.cargo_runs(), runs)
        with mock.patch.object(clean_target.subprocess, "run", side_effect=FileNotFoundError):
            self.assertTrue(clean_target.cargo_runs())

    def test_a_program_and_its_unit_tests_do_not_replace_each_other(self):
        debug = self.target / "debug"
        for mark, target in [("0123456789abcdef", "bin-ratchet"), ("fedcba9876543210", "test-bin-ratchet")]:
            touch(debug / ".fingerprint" / f"tool-{mark}" / f"{target}.json", 1)
        self.assertNotIn(self.old, clean_target.candidates(self.target))
        newer = touch(debug / "deps" / "ratchet-1111111111111111", 300, True)
        touch(debug / ".fingerprint" / "tool-1111111111111111" / "bin-ratchet.json", 1)
        found = clean_target.candidates(self.target)
        self.assertIn(self.old, found)
        self.assertNotIn(self.new, found)
        self.assertNotIn(newer, found)

    def test_a_file_that_another_run_removes_meanwhile_is_no_error(self):
        listed = [self.old, self.new, self.target / "debug" / "deps" / "ratchet-2222222222222222"]
        self.assertFalse(listed[2].exists())
        found = clean_target.stale(listed, {})
        self.assertNotIn(self.new, found)
        with mock.patch.object(clean_target, "candidates", return_value=found):
            clean_target.clean(self.target, dry_run=False)
        self.assertTrue(self.new.exists())
        self.assertFalse(self.old.exists())

    def test_a_missing_target_is_an_error(self):
        self.assertEqual(clean_target.main([str(Path(self.tmp.name) / "nope")]), 2)


if __name__ == "__main__":
    unittest.main()
