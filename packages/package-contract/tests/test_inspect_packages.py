"""Unit tests for inspect-packages.py: python3 packages/package-contract/tests/test_inspect_packages.py"""

import contextlib
import importlib.util
import io
import json
from contextlib import redirect_stdout
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("inspect_packages", HERE.parent / "inspect-packages.py")
inspect_packages = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(inspect_packages)
REPOSITORY = HERE / "repository"


def records(*argv):
    out = io.StringIO()
    with redirect_stdout(out):
        default = [] if "--packages" in argv else ["--packages", "pkg-fixture/*"]
        inspect_packages.main([str(REPOSITORY), *default, *argv])
    return {json.loads(line)["data"]["name"]: json.loads(line)["data"] for line in out.getvalue().splitlines()}


class FixtureMatchesAdapter(unittest.TestCase):
    def test_the_recorded_fixture_is_the_adapters_output(self):
        recorded = [json.loads(line) for line in (HERE / "fixtures/package-contract.ndjson").read_text().splitlines()]
        output = subprocess.check_output(
            [sys.executable, str(HERE.parent / "inspect-packages.py"), ".",
             "--packages", "pkg-fixture/*", "--guides", "guides"], cwd=REPOSITORY, text=True,
        )
        self.assertEqual(recorded, [json.loads(line) for line in output.splitlines()])

    def test_a_json_list_of_globs_is_the_same_as_repeated_flags(self):
        self.assertEqual(
            records("--packages", '["pkg-fixture/*"]', "--guides", "guides"),
            records("--packages", "pkg-fixture/*", "--guides", "guides"),
        )


class Examples(unittest.TestCase):
    def test_a_vendored_local_include_is_this_package_and_another_package_is_not(self):
        text = (
            "```yaml\ninclude:\n  - package: ./vendor/demo\n    with: {a: 1}\n"
            "  - package: ../other\n    with: {b: 2}\n```\n"
        )
        found = inspect_packages.examples("README.md", text, {"demo"}, {"other"})
        self.assertEqual(found, [("README.md:1", {"a": 1})])

    def test_a_block_that_does_not_parse_is_skipped(self):
        self.assertEqual(inspect_packages.examples("g.md", "```yaml\n: [\n```\n", {"demo"}, set()), [])

    def test_without_guides_only_the_readme_is_read(self):
        self.assertEqual(records()["good"]["guides"], [])
        self.assertEqual(records()["good"]["examples"], 1)


class Parameters(unittest.TestCase):
    def test_a_default_that_a_fragment_reads_reads_the_parameters_it_names(self):
        params = {
            "select": {"default": ["jobs of ${param:server}"]},
            "server": {"default": "${param:missing}"},
            "loop": {"default": "${param:loop}"},
            "unread": {"default": "${param:hidden}"},
            "hidden": {"default": ""},
        }
        self.assertEqual(
            inspect_packages.used_parameters("select: ${param:select}\nloop: ${param:loop}", params),
            {"select", "server", "missing", "loop"},
        )


class ReviewFindings(unittest.TestCase):
    def test_a_fence_does_not_run_on_into_a_later_block(self):
        text = "Intro\n\n```yaml\ninclude:\n  - package: ../foo\n```\n\nMore\n\n```sh\necho hi\n\n```\n"
        self.assertEqual(inspect_packages.examples("R.md", text, {"foo"}, set()), [("R.md:3", {})])

    def test_an_unreadable_package_is_skipped_and_the_others_still_print(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name, manifest in [("list", "- a\n"), ("str", "name: s\nversion: 1.0.0\nfragments: f.yaml\n"),
                                   ("num", "name: n\nversion: 1\nfragments: [5, /abs/*.yaml, ../x.yaml]\n"),
                                   ("bad", "name: [\n")]:
                (root / "packages" / name).mkdir(parents=True)
                (root / "packages" / name / "seikika-package.yaml").write_text(manifest)
            out, err = io.StringIO(), io.StringIO()
            with redirect_stdout(out), contextlib.redirect_stderr(err):
                self.assertEqual(inspect_packages.main([str(root)]), 0)
            names = sorted(json.loads(line)["data"]["name"] for line in out.getvalue().splitlines())
            self.assertEqual(names, ["n", "s"])
            self.assertIn("packages/bad", err.getvalue())
            self.assertIn("packages/list", err.getvalue())

    def test_a_yaml_date_in_a_default_or_example_does_not_stop_the_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "packages" / "dated"
            root.mkdir(parents=True)
            (root / "seikika-package.yaml").write_text(
                "name: dated\nversion: 1.0.0\nparameters:\n  since: {type: string, default: 2026-01-01, description: d}\n"
            )
            (root / "README.md").write_text("```yaml\ninclude:\n  - package: ./dated\n    with: {since: 2026-02-01}\n```\n")
            out = io.StringIO()
            with redirect_stdout(out):
                self.assertEqual(inspect_packages.main([tmp]), 0)
            self.assertEqual(json.loads(out.getvalue())["data"]["examples"], 1)

    def test_a_negation_must_govern_the_copy_verb(self):
        for prose in ["Instead of pinning a revision, copy a.py to tools/.", "If you don't use mise, copy a.py to tools/.",
                      "Copy the adapter from the revision you pin,\na.py, into tools/."]:
            self.assertEqual(inspect_packages.leaks(["a.py"], [("prose", prose)]), ["a.py"], prose)
        for prose in ["There is nothing to copy: a.py runs in place.", "Instead of copying a.py, include the package.",
                      "Do not copy a.py into your repository.", "You don't copy a.py anywhere.",
                      "You don\u2019t need to copy a.py.", "There is no need to copy a.py.",
                      "Copy the example.\n\nThen a.py runs."]:
            self.assertEqual(inspect_packages.leaks(["a.py"], [("prose", prose)]), [], prose)

    def test_a_derived_file_name_in_argv_is_not_a_leak(self):
        doc = {"connectors": [{"config": {"jobs": [{"command": ["tool", "--out=a.py.json"]}]}}]}
        self.assertEqual(inspect_packages.fragment_paths_to_scripts(doc, ["a.py"]), set())

    def test_a_shipped_file_run_through_the_token_is_not_a_program(self):
        doc = {"connectors": [{"config": {"jobs": [{"command": ["${seikika:package}/run.sh", "x"]}]}}]}
        self.assertEqual(inspect_packages.job_programs(doc), [])

    def test_a_fragment_that_runs_a_copied_path_leaks_and_the_token_does_not(self):
        doc = {"connectors": [{"config": {"jobs": [
            {"command": ["sh", "tools/scan.sh"]}, {"command": ["python3", "${seikika:package}/a.py"]}]}}]}
        self.assertEqual(inspect_packages.fragment_paths_to_scripts(doc, ["scan.sh", "a.py"]), {"scan.sh"})

    def test_bad_package_globs_are_usage_errors_and_an_empty_list_reads_nothing(self):
        for value in ["[bad", "[5]", "/abs/*", "../*"]:
            with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
                inspect_packages.main([str(REPOSITORY), "--packages", value])
        self.assertEqual(records("--packages", "[]"), {})


class Leaks(unittest.TestCase):
    def test_a_name_in_a_value_or_a_copy_step_leaks_and_a_mention_does_not(self):
        self.assertEqual(inspect_packages.leaks(["a.py"], [("value", '["python3", "tools/a.py"]')]), ["a.py"])
        self.assertEqual(inspect_packages.leaks(["a.py"], [("prose", "Copy `a.py` to tools/.")]), ["a.py"])
        self.assertEqual(inspect_packages.leaks(["a.py"], [("prose", "The package runs a.py for you.")]), [])
        self.assertEqual(inspect_packages.leaks(["a.py"], [("value", '"data.pyc"')]), [])
        self.assertEqual(inspect_packages.leaks(["a.py"], [("prose", "You no longer need to copy a.py.")]), [])
        self.assertEqual(inspect_packages.leaks(["a.py"], [("prose", "Copy it, e.g. a.py, to tools/.")]), ["a.py"])
        self.assertEqual(inspect_packages.leaks(["a.py"], [("prose", "Then a.py is copied by hand.")]), [])
        self.assertEqual(inspect_packages.leaks(["a.py"], [("value", '"${seikika:package}/a.py"')]), ["a.py"])

    def test_examples_templates_are_not_shipped_scripts(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "examples").mkdir()
            (root / "examples/producer.py").write_text("")
            (root / "seikika-package.yaml").write_text("name: t\nversion: 1.0.0\n")
            data = inspect_packages.inspect(root, root, "")["data"]
            self.assertEqual(data["scripts"], [])


class Programs(unittest.TestCase):
    def test_python_3_in_prose_names_python3_and_sh_needs_a_whole_word(self):
        self.assertTrue(inspect_packages.mentions("It needs Python 3 with PyYAML.", "python3"))
        self.assertFalse(inspect_packages.mentions("It shows the shell.", "sh"))
        self.assertTrue(inspect_packages.mentions("Run it with `sh`.", "sh"))

    def test_a_parameterised_command_or_config_names_no_program(self):
        doc = {"connectors": [
            {"config": "${param:config}"},
            {"config": {"jobs": [{"command": "${param:command}"}, {"command": ["seikika", "describe"]},
                                 {"command": ["${param:tool}", "x"]}, {"command": ["ruff", "check"]}]}},
        ]}
        self.assertEqual(inspect_packages.job_programs(doc), ["ruff"])


class Digest(unittest.TestCase):
    def test_review_tracks_external_guides_and_only_its_own(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            package = root / "demo"
            package.mkdir()
            (package / "seikika-package.yaml").write_text("name: demo\nversion: 1.0.0\n")
            guides = root / "docs"
            (guides / "demo").mkdir(parents=True)

            def version():
                return inspect_packages.inspect(root, package, "docs")["data"]["hash"]

            original = version()
            (guides / "other.md").write_text("Unrelated")
            self.assertEqual(version(), original)
            page = guides / "demo.mdx"
            page.write_text("Verify a standard")
            published = version()
            self.assertNotEqual(original, published)
            page.write_text("")
            self.assertNotEqual(version(), published)
            page.write_text("Verify a standard")
            nested = guides / "demo/example.md"
            page.rename(nested)
            self.assertNotEqual(version(), published)
            nested.unlink()
            self.assertEqual(version(), original)

    def test_the_hash_changes_with_a_file_and_ignores_tests(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "seikika-package.yaml").write_text("name: t\nversion: 1.0.0\n")
            (root / "tests").mkdir()
            first = inspect_packages.inspect(root, root, "")["data"]["hash"]
            (root / "tests/x.yaml").write_text("a: 1\n")
            self.assertEqual(inspect_packages.inspect(root, root, "")["data"]["hash"], first)
            (root / "README.md").write_text("# T\n")
            self.assertNotEqual(inspect_packages.inspect(root, root, "")["data"]["hash"], first)


if __name__ == "__main__":
    unittest.main()
