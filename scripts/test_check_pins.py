"""Unit tests for check-pins.py: python3 scripts/test_check_pins.py"""

import contextlib
import importlib.util
import io
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("check_pins", HERE / "check-pins.py")
check_pins = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(check_pins)
SITES = [
    "mise.toml", "package.json", "dist-workspace.toml", "scripts/ci-tools.sh",
    "scripts/requirements-publish.txt", "scripts/requirements-yamark.txt", "scripts/requirements-report.txt", "ruff.toml",
    "examples/reference-portal/tools/requirements.txt", ".github/actions/mise-tasks/action.yml",
    ".github/actions/install-dist/action.yml", ".github/workflows/release.yml", ".github/workflows/ci.yml",
]
# Every tracked package.json, for the engines.node floor; the copy is a git repository so the
# check lists them the way it does in a checkout.
MANIFESTS = subprocess.run(["git", "ls-files", "-z", "--", "package.json", "*/package.json"], cwd=HERE.parent,
                           capture_output=True, text=True, check=True).stdout.split("\0")[:-1]


def git(root, *args):
    subprocess.run(["git", "-c", "init.defaultBranch=main", *args], cwd=root, capture_output=True, check=True)


class CheckPins(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        for site in SITES + MANIFESTS:
            (self.root / site).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(HERE.parent / site, self.root / site)
        git(self.root, "init", "-q")
        original, check_pins.ROOT = check_pins.ROOT, self.root
        self.addCleanup(setattr, check_pins, "ROOT", original)

    def run_check(self, *argv):
        git(self.root, "add", "-A")
        err = io.StringIO()
        with contextlib.redirect_stderr(err), contextlib.redirect_stdout(io.StringIO()):
            code = check_pins.main(list(argv))
        return code, err.getvalue()

    def edit(self, site, old, new):
        path = self.root / site
        text = path.read_text()
        self.assertIn(old, text)
        path.write_text(text.replace(old, new))

    def test_the_repository_agrees(self):
        self.assertEqual(self.run_check(), (0, ""))

    def test_a_ci_download_at_another_version_is_named(self):
        self.edit("scripts/ci-tools.sh", "download/v1.7.12/actionlint_1.7.12", "download/v1.7.13/actionlint_1.7.13")
        code, err = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn("scripts/ci-tools.sh (actionlint): pins aqua:rhysd/actionlint 1.7.13, mise.toml pins 1.7.12", err)

    def test_an_npm_tarball_version_is_read(self):
        self.edit("scripts/ci-tools.sh", "/bats/-/bats-1.12.0.tgz", "/bats/-/bats-1.13.0.tgz")
        self.assertIn("(bats): pins aqua:bats-core/bats-core 1.13.0", self.run_check()[1])

    def test_the_gofmt_archive_and_ci_use_the_go_pin(self):
        self.edit("scripts/ci-tools.sh", "/dl/go1.27.4.linux-", "/dl/go1.27.3.linux-")
        self.edit(".github/workflows/ci.yml", "go-version: 1.27.4", "go-version: 1.27.3")
        code, err = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn("scripts/ci-tools.sh (gofmt): pins go 1.27.3, mise.toml pins 1.27.4", err)
        self.assertIn(".github/workflows/ci.yml: pins go 1.27.3, mise.toml pins 1.27.4", err)

    def test_a_tag_at_the_end_of_a_url_is_read(self):
        self.edit("scripts/ci-tools.sh", "download/v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz",
                  "archive/refs/tags/v1.7.13\n")
        self.assertIn("(actionlint): pins aqua:rhysd/actionlint 1.7.13", self.run_check()[1])

    def test_a_new_installer_case_must_be_placed(self):
        self.edit("scripts/ci-tools.sh", "    opa)\n", "    newtool) fetch x https://example.org/download/v1.0.0/x.tgz ;;\n    opa)\n")
        self.assertIn("installs newtool; add it to mise.toml or to CI_ONLY", self.run_check()[1])

    def test_the_mise_action_follows_min_version(self):
        self.edit("mise.toml", 'min_version = "2026.11.14"', 'min_version = "2026.12.1"')
        err = self.run_check()[1]
        self.assertIn(".github/actions/mise-tasks/action.yml: pins min_version 2026.11.14, mise.toml pins 2026.12.1", err)
        self.assertIn("scripts/ci-tools.sh (mise)", err)

    def test_pnpm_dist_and_requirements_drift_are_named(self):
        self.edit("package.json", '"pnpm@11.25.0"', '"pnpm@11.26.0"')
        self.edit(".github/workflows/release.yml", "download/v0.34.0/", "download/v0.35.0/")
        self.edit("scripts/requirements-report.txt", "pyyaml==6.0.4", "pyyaml==6.0.3")
        err = self.run_check()[1]
        self.assertIn("package.json (packageManager): pins pnpm 11.26.0", err)
        self.assertIn(".github/workflows/release.yml: pins cargo-dist 0.35.0", err)
        self.assertIn("scripts/requirements-report.txt: pins pyyaml 6.0.3", err)

    def test_ruffs_required_version_follows_the_pin(self):
        self.edit("ruff.toml", 'required-version = "==0.14.0"', 'required-version = "==0.16.9"')
        code, err = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn("ruff.toml (required-version): pins ruff 0.16.9, mise.toml pins 0.14.0", err)

    def test_a_missing_site_is_a_failure_not_a_pass(self):
        (self.root / "scripts/requirements-yamark.txt").unlink()
        err = self.run_check()[1]
        self.assertIn("scripts/requirements-yamark.txt: cannot read", err)

    def test_an_engines_floor_below_the_node_pin_is_named(self):
        self.edit("npm/ui/package.json", '"node": ">=24"', '"node": ">=22"')
        code, err = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn("npm/ui/package.json: engines.node '>=22' admits Node below 24, mise.toml pins node 24", err)

    def test_a_new_manifest_is_checked_and_an_open_range_has_no_floor(self):
        (self.root / "tools/new").mkdir(parents=True)
        (self.root / "tools/new/package.json").write_text('{"engines": {"node": "<26"}}')
        self.assertIn("tools/new/package.json: engines.node '<26' admits Node below 24", self.run_check()[1])

    def test_exempt_untracked_and_engineless_manifests_are_skipped(self):
        self.edit("extensions/connectors/node/package.json", '"node": ">=22"', '"node": ">=18"')
        (self.root / "untracked").mkdir()
        (self.root / "untracked/package.json").write_text('{"engines": {"node": ">=18"}}')
        (self.root / ".gitignore").write_text("untracked/\n")
        (self.root / "bare").mkdir()
        (self.root / "bare/package.json").write_text('{"name": "bare"}')
        self.assertEqual(self.run_check(), (0, ""))

    def test_an_unreadable_manifest_or_node_pin_is_a_failure(self):
        (self.root / "npm/ui/package.json").write_text("{")
        self.assertIn("npm/ui/package.json: cannot parse", self.run_check()[1])
        self.edit("mise.toml", 'node = "24"\n', "")
        self.assertIn("mise.toml: [tools] has no node major", self.run_check()[1])

    def test_a_checkout_git_cannot_list_is_a_failure(self):
        shutil.rmtree(self.root / ".git")
        with contextlib.redirect_stderr(io.StringIO()) as err, contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(check_pins.main([]), 1)
        self.assertIn("package.json: `git ls-files` failed", err.getvalue())

    def test_the_floor_is_the_lowest_alternative(self):
        self.assertEqual(check_pins.node_floor("^24.1 || 26"), 24)
        self.assertEqual(check_pins.node_floor(">=20 || >=24"), 20)
        self.assertEqual(check_pins.node_floor("24.x"), 24)
        self.assertIsNone(check_pins.node_floor("*"))

    def test_the_portal_pins_are_compared_by_short_name(self):
        stub = self.root / "seikika"
        stub.write_text(
            f"#!{sys.executable}\n"
            "print('[tools]\\n\"pipx:ruff\" = \"0.15.0\"\\n\"aqua:rhysd/actionlint\" = \"1.7.12\"\\n\"pipx:newtool\" = \"1.0.0\"')\n"
        )
        stub.chmod(0o755)
        code, err = self.run_check("--seikika", str(stub))
        self.assertEqual(code, 1)
        self.assertIn(".seikika (tools: pipx:ruff): pins ruff 0.15.0, mise.toml pins 0.14.0", err)
        self.assertIn(".seikika (tools: pipx:newtool): pins pipx:newtool 1.0.0, which mise.toml does not list", err)
        self.assertNotIn("actionlint", err)

    def test_a_portal_listing_that_fails_is_a_failure(self):
        code, err = self.run_check("--seikika", str(self.root / "missing-seikika"))
        self.assertEqual(code, 1)
        self.assertIn("`seikika tools config` failed", err)


if __name__ == "__main__":
    unittest.main()
