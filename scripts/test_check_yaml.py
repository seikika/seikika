#!/usr/bin/env python3
"""Tests for check-yaml.py: only the pinned yamark checks the files, --write converges
and a file whose content Yamark changed is restored.

python3 scripts/test_check_yaml.py      (part of mise run check:yaml)
"""

import contextlib
import importlib.util
import io
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    "check_yaml", ROOT / "scripts/check-yaml.py"
)
check_yaml = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check_yaml)


class Distribution:
    """A stand-in for importlib.metadata.Distribution, installed under `base`."""

    def __init__(self, name, version, base, files):
        self.metadata = {"Name": name}
        self.version = version
        self.base = base
        self.files = files

    def locate_file(self, file):
        return self.base / file


class Versions(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        (self.root / "bin").mkdir()
        self.executable = self.root / "bin/yamark"
        self.executable.write_text("")

    def tearDown(self):
        self.tmp.cleanup()

    def installed(self, *distributions):
        return check_yaml.installed_version(self.executable, lambda: distributions)

    def test_the_version_comes_from_the_package_that_installed_the_executable(self):
        other = Distribution("ruff", "0.14.0", self.root, ["bin/yamark"])
        yamark = Distribution("yamark", "0.6.1", self.root / "lib", ["../bin/yamark"])
        self.assertEqual(self.installed(other, yamark), "0.6.1")

    def test_a_yamark_package_that_installed_another_copy_does_not_count(self):
        elsewhere = Distribution("yamark", "0.6.1", self.root / "venv", ["bin/yamark"])
        self.assertIsNone(self.installed(elsewhere))

    def test_only_the_pinned_version_may_check(self):
        self.assertIsNone(check_yaml.version_problem("/bin/yamark", "0.6.1", "0.6.1"))
        for executable, installed, needed in (
            (None, None, "not on PATH"),
            ("/bin/yamark", None, "cannot tell which yamark /bin/yamark is"),
            ("/bin/yamark", "0.7.0", "yamark 0.7.0 at /bin/yamark, but CI pins 0.6.1"),
        ):
            problem = check_yaml.version_problem(executable, installed, "0.6.1")
            self.assertIn(needed, problem)
            self.assertIn(check_yaml.INSTALL, problem)

    def test_the_pin_is_read_from_the_requirements_ci_installs(self):
        (self.root / "scripts").mkdir()
        requirements = self.root / check_yaml.REQUIREMENTS
        requirements.write_text("# pin\nyamark==0.6.1 \\\n    --hash=sha256:00\n")
        self.assertEqual(check_yaml.pinned_version(self.root), "0.6.1")
        requirements.write_text("# no pin\n")
        with self.assertRaises(SystemExit):
            check_yaml.pinned_version(self.root)


class Yamark:
    """A yamark whose format needs `passes` writes before --check passes, like 0.6.1 (#451)."""

    def __init__(self, passes):
        self.left = passes
        self.calls = []

    def __call__(self, argv):
        self.calls.append(argv[1:])
        if "--check" in argv:
            return 0 if self.left == 0 else 1
        self.left = max(self.left - 1, 0)
        return 0


class WriteUntilStable(unittest.TestCase):
    def test_a_second_pass_formats_what_the_first_left(self):
        yamark = Yamark(passes=2)
        status = check_yaml.write_until_stable("yamark", ["a.yaml"], yamark)
        self.assertEqual(status, 0)
        self.assertEqual(
            yamark.calls,
            [["format", "a.yaml"], ["format", "--check", "a.yaml"]] * 2,
        )

    def test_formatted_files_take_one_pass(self):
        yamark = Yamark(passes=0)
        self.assertEqual(check_yaml.write_until_stable("yamark", ["a.yaml"], yamark), 0)
        self.assertEqual(len(yamark.calls), 2)

    def test_files_that_never_converge_fail_after_the_last_pass(self):
        yamark = Yamark(passes=10)
        status = check_yaml.write_until_stable("yamark", ["a.yaml"], yamark, passes=3)
        self.assertEqual(status, 1)
        self.assertEqual(len(yamark.calls), 6)


# What Yamark 0.6.1 writes (second) for two valid inputs (first), exiting 0 (#664).
APOSTROPHE = (
    """\
kinds:
  - name: x
    fields:
      glob: {type: string, description: The entry's path glob.}
      other: {type: string, description: A long enough description that it cannot fit in eighty columns.}
""",
    """\
kinds:
  - name: x
    fields:
      glob: {type: "string, description: The entry's path glob.}"}
      other:
        type: string
        description: A long enough description that it cannot fit in eighty columns.
""",
)
INLINE_DOCUMENT = (
    """\
a: 1
--- {kind: Resource, metadata: {name: payments-db}, spec: {type: database, system: checkout}}
""",
    """\
a: 1
--- kind: Resource
metadata: {name: payments-db}
spec: {type: database, system: checkout}
""",
)


class Unformatted(unittest.TestCase):
    def test_every_refused_file_is_named_in_order(self):
        files = [f"{n}.yaml" for n in range(9)]
        bad = {"0.yaml", "4.yaml", "8.yaml"}
        found = check_yaml.unformatted(files, lambda some: not bad & set(some))
        self.assertEqual(found, sorted(bad))
        self.assertEqual(check_yaml.unformatted(files, lambda some: True), [])


class ContentChange(unittest.TestCase):
    def change(self, before, after):
        return check_yaml.content_change(
            before.encode(), after.encode(), check_yaml.core_loader()
        )

    def test_an_apostrophe_that_swallows_the_next_keys_is_a_change(self):
        change = self.change(*APOSTROPHE)
        self.assertIn(
            "line 4, /kinds/0/fields/glob/type: str 'string' became str", change
        )

    def test_a_result_that_does_not_parse_is_a_change(self):
        self.assertIn("the result does not parse", self.change(*INLINE_DOCUMENT))

    def test_an_original_that_does_not_parse_cannot_be_compared(self):
        self.assertIn("the original does not parse", self.change("a: [", "a: []"))

    def test_layout_quotes_and_yaml_1_1_words_are_not_changes(self):
        for before, after in (
            (
                'a: "on"\nb: "1:30"\nc: "2026-12-25"\n',
                "{a: on, b: 1:30, c: 2026-12-25}\n",
            ),
            ("a: >-\n  one\n  two\n", "a: one two\n"),
            ("a: ~\nb:\n", "{a: null, b: null}\n"),
            ("a: &x [1]\nb: *x\n", "{a: &x [1], b: *x}\n"),
            ("a: &x [*x]\n", "a: &x\n  - *x\n"),
        ):
            with self.subTest(before=before):
                self.assertIsNone(self.change(before, after))

    def test_types_keys_counts_and_documents_are_compared(self):
        for before, after, needed in (
            ('a: "1"\n', "a: 1\n", "/a: str '1' became int '1'"),
            ('a: "true"\n', "a: true\n", "became bool"),
            ("a: 1\n", "b: 1\n", "/a (key): str 'a' became str 'b'"),
            ("a: [1, 2]\n", "a: [1]\n", "/a: 2 entries became 1"),
            ("a: [1]\n", "a: {b: 1}\n", "seq 'a sequence' became map 'a mapping'"),
            ("a: 1\n--- 2\n", "a: 1\n", "2 document(s) became 1"),
        ):
            with self.subTest(before=before):
                self.assertIn(needed, self.change(before, after))


class WriteSafely(unittest.TestCase):
    def write(self, rewrite):
        """Run write_safely over two files with a yamark that applies `rewrite`."""
        with (
            tempfile.TemporaryDirectory() as directory,
            contextlib.redirect_stderr(io.StringIO()) as stderr,
            contextlib.redirect_stdout(io.StringIO()),
        ):
            root = Path(directory)
            (root / "good.yaml").write_text("a:   1\n")
            (root / "bad.yaml").write_text("b:   1\n")

            def run(argv):
                if "--check" not in argv:
                    for name, text in rewrite.items():
                        (root / name).write_text(text)
                return 0

            status = check_yaml.write_safely(
                "yamark", ["good.yaml", "bad.yaml"], run, check_yaml.core_loader(), root
            )
            texts = [(root / name).read_text() for name in ("good.yaml", "bad.yaml")]
        return status, texts, stderr.getvalue()

    def test_only_the_file_whose_content_changed_is_restored(self):
        status, texts, stderr = self.write(
            {"good.yaml": "a: 1\n", "bad.yaml": "b: 2\n"}
        )
        self.assertEqual(status, 4)
        self.assertEqual(texts, ["a: 1\n", "b:   1\n"])
        self.assertIn("bad.yaml: line 1, /b: int '1' became int '2'", stderr)
        self.assertNotIn("good.yaml", stderr)

    def test_a_format_that_keeps_the_content_succeeds(self):
        status, texts, stderr = self.write(
            {"good.yaml": "a: 1\n", "bad.yaml": "b: 1\n"}
        )
        self.assertEqual((status, stderr), (0, ""))
        self.assertEqual(texts, ["a: 1\n", "b: 1\n"])

    def test_write_formats_nothing_when_the_result_cannot_be_verified(self):
        with (
            mock.patch("sys.argv", ["check-yaml.py", "--write"]),
            mock.patch.object(check_yaml, "version_problem", return_value=None),
            mock.patch.object(check_yaml, "core_loader", return_value=None),
            mock.patch.object(check_yaml, "run_yamark") as run,
            contextlib.redirect_stderr(io.StringIO()) as stderr,
        ):
            self.assertEqual(check_yaml.main(), 2)
        self.assertIn("needs PyYAML", stderr.getvalue())
        run.assert_not_called()


class TrackedPaths(unittest.TestCase):
    def test_an_unstaged_yaml_move_is_reported_before_running_yamark(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            original = root / "old name.yaml"
            original.write_text("key: value\n")
            subprocess.run(["git", "add", original.name], cwd=root, check=True)
            original.rename(root / "new name.yaml")
            for args in ([], ["--write"]):
                with (
                    self.subTest(args=args),
                    mock.patch.object(check_yaml, "ROOT", root),
                    mock.patch("sys.argv", ["check-yaml.py", *args]),
                    mock.patch.object(check_yaml, "run_yamark") as run,
                    contextlib.redirect_stderr(io.StringIO()) as stderr,
                ):
                    self.assertEqual(check_yaml.main(), 3)
                    self.assertIn("old name.yaml", stderr.getvalue())
                    self.assertIn("stage the deletion or rename", stderr.getvalue())
                    run.assert_not_called()


if __name__ == "__main__":
    unittest.main()
