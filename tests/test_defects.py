"""Exercise defects upstream of the verifier in disposable workspaces.

Run from the repository root after building the CLI and rust-metrics. Set
SEIKIKA_NATIVE_CONTROLS=1 to require the optional tools in standards/README.md.
"""

import contextlib
import csv
import io
import json
import os
from pathlib import Path
import shutil
import re
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path.cwd() / "tools"))
import check
import observe

ROOT = Path.cwd()

with Path("standards/inventory.tsv").open() as stream:
    ENTRIES = {row[0]: row for row in list(csv.reader(stream, delimiter="\t"))[1:]}


class Fixture(unittest.TestCase):
    def setUp(self):
        scratch = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.receipts = scratch / "receipts"
        self.receipts.mkdir()
        tree = scratch / "tree"
        os.environ["CARGO_TARGET_DIR"] = str(observe.TARGET)
        tree.mkdir()
        for path in ("tools", "standards", "examples", "tests", "trial"):
            shutil.copytree(ROOT / path, tree / path)
        self.enterContext(contextlib.chdir(tree))
        self.cache = {}

    def observe_row(self, slug, expected="fail", name="seikika", **facts):
        with contextlib.redirect_stderr(io.StringIO()) as errors:
            row = check.assess(self.receipts, ENTRIES[slug], name, self.cache)
        self.assertEqual(row["status"], expected, (slug, row, errors.getvalue()))
        if expected != "unknown":
            self.assertEqual(row["basis"], "evaluated", row)
        for key, value in facts.items():
            self.assertEqual(row["facts"][key], value, (slug, row))
        return row

    def remeasure(self):
        self.cache.clear()
        self.receipts = self.receipts.parent / (self.receipts.name + "-next")
        self.receipts.mkdir()

    def copy_repo(self):
        for path in ("src", "core", ".opencodereview", ".github"):
            shutil.copytree(ROOT / path, path)
        for path in ROOT.iterdir():
            if path.is_file() and path.name != ".git" and path.suffix != ".pk8":
                shutil.copy(path, path.name)

    def crate(self, code):
        shutil.copy(ROOT / "rust-toolchain.toml", ".")
        Path("Cargo.toml").write_text(
            '[package]\nname = "measurement-probe"\nversion = "0.1.0"\nedition = "2024"\n'
            "[profile.dev]\ndebug = 0\n"
        )
        Path("Cargo.lock").write_text(
            'version = 4\n[[package]]\nname = "measurement-probe"\nversion = "0.1.0"\n'
        )
        Path("src").mkdir()
        Path("src/lib.rs").write_text(code)
        # No integration tests from the host project belong to this tiny crate.
        Path("tests").rename("host_tests")


class Defects(Fixture):
    def test_control_inventory(self):
        with Path("tests/defects.tsv").open() as stream:
            controls = list(csv.DictReader(stream, delimiter="\t"))
        self.assertEqual(
            {slug for slug, mode, _ in ENTRIES.values() if mode != "review"},
            {row["clause"] for row in controls},
        )
        for row in controls:
            method = row["control"]
            if row["clause"] == "behavior":
                self.assertIn(f"fn {method}()", Path("tests/governance.rs").read_text())
            else:
                self.assertTrue(
                    any(hasattr(cls, method) for cls in (Defects, NativeTools)), row
                )

    def test_empty_unit_suite(self):
        self.crate("pub fn run() {}\n")
        Path("tests").mkdir()
        Path("tests/good.rs").write_text("#[test] fn good(){ assert_eq!(1+1,2); }\n")
        self.observe_row("tests", "pass", "measurement-probe", passed=1)
        self.observe_row(
            "rust-unit-evidence", name="measurement-probe", executed_unit_tests=0
        )

    def test_hidden_and_missing_guidance(self):
        self.copy_repo()
        self.assertEqual(observe.hidden_controls("❤️"), 0)
        self.assertEqual(observe.hidden_controls("<!-- note -->\u00adX\ufe0f"), 3)
        Path("AGENTS.md").write_text("# Rules\nmake check\n")
        self.observe_row("agent-guidance", decision_link=False)
        rules = Path(".opencodereview/rules/edit-seikika-rust.md")
        rules.write_bytes(b"x" * 524288)
        self.remeasure()
        self.observe_row("review-configuration", "pass", max_checklist_bytes=524288)
        rules.write_bytes(b"x" * 524289)
        self.remeasure()
        self.observe_row("review-configuration", max_checklist_bytes=524289)
        Path("unassigned.yaml").touch()
        self.remeasure()
        self.observe_row("language-inventory", unassigned=1)

    def test_rust_targets(self):
        self.crate(
            "pub fn f( ) { let unused = 0; }\n"
            "#[test] fn ok() { assert_eq!(1+1, 2); }\n"
            "#[test] #[ignore] fn skipped() {}\n"
            "#[test] fn failure() { panic!(); }\n"
        )
        self.observe_row(
            "tests", name="measurement-probe", passed=1, skipped=1, failed=1
        )
        self.observe_row("rust-format", format_exit=1)
        self.observe_row("clippy-clean", name="measurement-probe", exitCode=101)

    def test_rust_source(self):
        self.crate(
            "pub fn f(x: Option<u8>) -> u8 {\n"
            + "if x.is_none() { return 0; }\n" * 31
            + "let _ = x.unwrap();\n" * 12
            + "let _ = x;\n" * 110
            + "1\n}\n"
        )
        name = "measurement-probe"
        self.observe_row("crate-docs", name=name, crate_doc=False)
        self.observe_row("crate-tests", name=name, tests=0)
        self.observe_row("test-density", name=name, tests_per_kloc=0)
        for slug in ("api-docs", "complete-api-docs"):
            self.observe_row(slug, name=name, doc_percent=0)
        for slug in ("function-size", "short-functions"):
            self.observe_row(slug, name=name, max_lines=156)
        for slug in ("function-complexity", "simple-functions"):
            self.observe_row(slug, name=name, max_complexity=32)
        self.observe_row("panic-budget", name=name, unwraps_per_kloc_ceiling=77)
        self.remeasure()
        Path("tests").mkdir()
        Path("tests/empty.rs").write_text(
            "#[test] fn trivial() { assert!(true); }\n"
            "#[cfg(any())] #[test] fn disabled() { panic!(); }\n"
            "#[ignore] #[test] fn ignored() { panic!(); }\n"
        )
        self.observe_row(
            "crate-tests",
            name=name,
            tests=3,
            assertion_gaps=1,
            unexplained_ignores=1,
            disabled_tests=1,
        )

    def test_cargo_inventory(self):
        self.copy_repo()
        initial = observe.cargo_inventory()
        manifest = Path("core/Cargo.toml")
        manifest.write_text(
            manifest.read_text().replace("hex.workspace = true", 'hex = "*"')
        )
        Path("core/src/leak.rs").write_text('include!("../../src/main.rs");\n')
        with Path("Cargo.lock").open("a") as stream:
            stream.write('\n[[package]]\nname = "base64"\nversion = "0.1.0"\n')
        self.observe_row("bounded-dependencies", unbounded=1)
        self.observe_row("shared-dependencies", not_inherited=1)
        self.observe_row("crate-boundaries", private_imports=1)
        self.observe_row(
            "single-version", multiple_versions=initial["multiple_versions"] + 1
        )

    def test_lockfile_wrong_version(self):
        self.copy_repo()
        source = Path("Cargo.lock")
        before = source.read_text()
        source.write_text(
            re.sub(
                'name = "base64"\nversion = "[^"]+"',
                'name = "base64"\nversion = "0.1.0"',
                before,
            )
        )
        self.assertNotEqual(before, source.read_text())
        row = self.observe_row("bounded-dependencies", expected="unknown")
        self.assertEqual(row["basis"], "missing_facts")
        self.assertNotIn("unlocked", row["facts"])

    def test_repository_files(self):
        self.copy_repo()
        Path("AGENTS.md").write_text("# Guidance\nmake checkers\n")
        Path("broken.md").write_text("# \n[missing](absent.md)\n")
        Path("trial/README.md").unlink()
        Path("examples/token.txt").write_text("ghp_" + "X" * 36)
        Path("future.go").touch()
        Path("Makefile").write_text("build:\ncheck:\nstandards:\nreplay:\n")
        Path(".github/CODEOWNERS").write_text("")
        Path("SECURITY.md").write_text("# Security\n")
        self.observe_row("agent-guidance", test_command=False)
        row = self.observe_row("documentation", missing_titles=1)
        self.assertGreater(row["facts"]["broken_links"], 0)
        self.observe_row("example-guides", unchecked_guides=1)
        self.observe_row("secret-hygiene", secret_markers=1)
        self.observe_row("language-inventory", unassigned=1)
        self.observe_row("local-tasks", missing_tasks=4)
        self.observe_row("review-configuration", owned=False)
        self.observe_row("supply-chain", security_policy=False)

    def test_command_examples(self):
        Path("README.md").write_text('# Probe\n"$s" verify clause subject receipt\n')
        Path("tests/cli.rs").write_text('// "verify"\n')
        Path("examples/demo.py").write_text('# "verify"\n')
        self.observe_row(
            "cli-examples", name="verify", documented=True, exercised=False
        )

    def test_missing_help_fields(self):
        help_text = observe.run(observe.CLI, "verify", "--help").stdout
        lines = [line for line in help_text.splitlines() if "--json " not in line]
        lines[0] = ""
        lines = ["  <CLAUSE>" if s.startswith("  <CLAUSE>") else s for s in lines]
        facts = observe.help_facts("\n".join(lines))
        self.assertEqual(facts["help_chars"], 0)
        self.assertEqual(facts["undocumented_args"], 1)
        self.assertFalse(facts["json_option"])
        Path("README.md").write_text("# Commands\n")
        for name in ("run", "verify", "assess"):
            self.observe_row("cli-json", "pass", name, json_option=True)

    def test_clause_guidance(self):
        path = Path("standards/tests.yaml")
        path.write_text(
            path.read_text().replace(
                "Restore test discovery, enable skipped tests and fix failing cases.",
                "Do better.",
            )
        )
        result = observe.run(
            observe.CLI, "verify", path, path, "missing.json", "--json", allowed=(2,)
        )
        clause = json.loads(result.stdout)["clause"]
        with contextlib.redirect_stderr(io.StringIO()):
            facts = observe.guidance({"tests": clause})
        self.assertEqual(facts["fix_words"], 2)
        self.assertFalse(facts["specific_fix"])

    def test_signed_evidence_and_package(self):
        # The adapters themselves challenge the live CLI with wrong keys, stale
        # evidence, a stricter threshold, a changed pin and a path escape.
        self.observe_row("evidence-boundaries", "pass", wrong_key_rejected=True)
        self.observe_row("policy-replay", "pass", changed_threshold=True)
        self.observe_row("package-integrity", "pass", tamper_rejected=True)


@unittest.skipUnless(
    os.getenv("SEIKIKA_NATIVE_CONTROLS") == "1", "optional native tools"
)
class NativeTools(Fixture):
    def test_external_scanners(self):
        shutil.copy(ROOT / "Cargo.lock", "Cargo.lock")
        with Path("Cargo.lock").open("a") as stream:
            stream.write(
                '\n[[package]]\nname = "time"\nversion = "0.1.44"\n'
                'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
            )
        self.observe_row("advisories")
        self.observe_row("openssf", name="License", score=0)
        Path("bad.py").write_text("print(missing)  # noqa: F821\n")
        shutil.copy(ROOT / "ruff.toml", "ruff.toml")
        self.observe_row("python-clean", findings=1)
        Path("bad.yaml").write_text("items:   [a,  b]\n")
        self.observe_row("yaml-format", changes=1)

    def test_rust_coverage(self):
        self.crate(
            "pub fn never_run() -> u8 { 42 }\n"
            "#[test] fn ok() { assert_eq!(1 + 1, 2); }\n"
        )
        name = "measurement-probe"
        self.observe_row("rust-line-report", "pass", name)
        self.observe_row("rust-line-coverage", name=name)
        self.remeasure()
        Path("src/omitted.rs").write_text("pub fn unlinked() {}\n")
        self.observe_row("rust-line-report", "unknown", name)

    def test_python_coverage(self):
        for file in ("examples/demo.py", "trial/replay.py", "tests/test_standards.py"):
            Path(file).write_text("pass\n")
        Path("missed.py").write_text("value = 1\n")
        self.observe_row("python-line-report", "pass")
        self.observe_row("python-line-coverage")
        self.remeasure()
        Path("invalid.py").write_text("def broken(:\n")
        self.observe_row("python-line-report", "unknown")


if __name__ == "__main__":
    unittest.main()
