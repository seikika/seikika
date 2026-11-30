#!/usr/bin/env python3
"""Offline CLI and packed-consumer tests for independent npm releases."""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
FIXTURE = SCRIPTS / "testdata/apply-changesets/dynamic-includes"


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + "\n")


def load(path):
    return json.loads(path.read_text())


def snapshot(root):
    return {p.relative_to(root): p.read_bytes() for p in root.rglob("*") if p.is_file()}


class ReleaseTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.work = Path(tmp.name)
        self.root = self.work / "workspace"
        shutil.copytree(FIXTURE, self.root)
        self.changes = self.root / ".changeset"
        (self.changes / "demo-minor.md").unlink()
        config = load(self.changes / "config.json")
        config["includes"].append({"kind": "npm", "globs": ["modules/*/package.json"]})
        write_json(self.changes / "config.json", config)
        write_json(
            self.root / "package.json",
            {"name": "fixture", "private": True, "workspaces": ["modules/*"]},
        )
        self.pkg("core", "0.2.3")
        self.pkg("adapter", "1.0.0", dependencies={"@fixture/core": "^0.2.0"})
        self.pkg("app", "3.1.4", dependencies={"@fixture/adapter": "1.0.0"})
        self.npm(self.root, "install", "--package-lock-only")

    def pkg(self, name, version, **fields):
        folder = self.root / "modules" / name
        write_json(
            folder / "package.json",
            {"name": f"@fixture/{name}", "version": version, **fields},
        )
        (folder / "index.js").write_text(
            'module.exports = require("./package.json").version;\n'
        )

    def npm(self, cwd, *args):
        subprocess.run(
            ["npm", *args, "--offline", "--ignore-scripts", "--no-audit", "--no-fund"],
            cwd=cwd,
            check=True,
            capture_output=True,
            text=True,
            env={**os.environ, "npm_config_cache": str(self.work / "cache")},
        )

    def intent(self, file, entries):
        (self.changes / (file + ".md")).write_text(
            "---\n" + entries + "\n---\n\n" + file + "\n"
        )

    def cli(self, *args, success=True):
        result = subprocess.run(
            [
                "node",
                SCRIPTS / "release/apply.ts",
                "--root",
                self.root,
                *args,
            ],
            text=True,
            capture_output=True,
            timeout=15,
        )
        self.assertEqual(result.returncode == 0, success, result.stderr)
        return result

    def parity(self):
        before = snapshot(self.root)
        preview = self.cli("--dry-run").stdout
        self.assertEqual(snapshot(self.root), before)
        self.assertEqual(self.cli().stdout, preview)
        after = snapshot(self.root)
        self.assertEqual(self.cli().stdout.strip(), "No pending changesets")
        self.assertEqual(snapshot(self.root), after)
        return preview

    def rejected(self, message):
        before = snapshot(self.root)
        for args in (("--dry-run",), ()):
            self.assertIn(message, self.cli(*args, success=False).stderr)
            self.assertEqual(snapshot(self.root), before)

    def test_mixed_cascade_pack_and_consume(self):
        self.intent("mixed", '"actions/demo": patch\n"@fixture/core": minor')
        self.intent("smaller", '"@fixture/core": patch')
        log = self.parity()
        for result in (
            "seikika 0.3.0 -> 0.3.1",
            "core -> 0.3.0",
            "adapter -> 1.0.1",
            "app -> 3.1.5",
        ):
            self.assertIn(result, log)
        self.assertIn("mixed", (self.root / "CHANGELOG.md").read_text())
        self.assertNotIn("smaller", (self.root / "CHANGELOG.md").read_text())
        self.assertIn("smaller", (self.root / "modules/core/CHANGELOG.md").read_text())
        for package in ("alpha", "beta"):
            self.assertIn(
                "version: 0.3.1",
                (self.root / "packages" / package / "seikika-package.yaml").read_text(),
            )
        lock = self.root / "package-lock.json"
        planned = load(lock)
        self.assertEqual(
            planned["packages"]["modules/adapter"]["dependencies"]["@fixture/core"],
            "^0.3.0",
        )
        self.npm(self.root, "ci")
        self.npm(self.root, "install", "--package-lock-only")
        self.assertEqual(load(lock), planned)
        tarballs = self.work / "packs"
        tarballs.mkdir()
        for folder in (self.root / "modules").iterdir():
            self.npm(folder, "pack", "--pack-destination", str(tarballs))
        consumer = self.work / "consumer"
        write_json(consumer / "package.json", {"name": "consumer", "private": True})
        self.npm(consumer, "install", *sorted(tarballs.glob("*.tgz")))
        self.npm(consumer, "ls", "--all")
        subprocess.run(
            [
                "node",
                "-e",
                """
const assert = require('node:assert/strict');
const fromApp = require('node:module').createRequire(require.resolve('@fixture/app'));
const fromAdapter = require('node:module').createRequire(fromApp.resolve('@fixture/adapter'));
assert.equal(require('@fixture/app'), '3.1.5');
assert.equal(fromApp('@fixture/adapter'), '1.0.1');
assert.equal(fromAdapter('@fixture/core'), '0.3.0');
""",
            ],
            cwd=consumer,
            check=True,
        )

    def test_npm_only_compatible_range(self):
        (self.root / "Cargo.toml").unlink()
        config = load(self.changes / "config.json")
        del config["registry"]
        write_json(self.changes / "config.json", config)
        self.intent("fix", '"@fixture/core": patch')
        before = snapshot(self.root)
        self.assertIn("core -> 0.2.4", self.parity())
        after = snapshot(self.root)
        changed = {
            str(k)
            for k in before.keys() | after.keys()
            if before.get(k) != after.get(k)
        }
        self.assertEqual(
            changed,
            {
                ".changeset/fix.md",
                "package-lock.json",
                "modules/core/package.json",
                "modules/core/CHANGELOG.md",
            },
        )

    def test_upstream_peer_range_keeps_explicit_minor(self):
        self.pkg("adapter", "1.0.0", peerDependencies={"@fixture/core": "~0.2.3"})
        self.npm(self.root, "install", "--package-lock-only")
        self.intent("break", '"@fixture/core": major\n"@fixture/adapter": minor')
        plan = self.parity()
        self.assertIn("adapter -> 1.1.0", plan)
        self.assertEqual(
            load(self.root / "modules/adapter/package.json")["peerDependencies"][
                "@fixture/core"
            ],
            "~1.0.0",
        )
        self.npm(self.root, "ci")

    def test_upstream_dev_dependency_edit_without_release(self):
        self.pkg("adapter", "1.0.0", devDependencies={"@fixture/core": "0.2.3"})
        self.npm(self.root, "install", "--package-lock-only")
        self.intent("fix", '"@fixture/core": patch')
        self.parity()
        adapter = load(self.root / "modules/adapter/package.json")
        self.assertEqual(adapter["version"], "1.0.0")
        self.assertEqual(adapter["devDependencies"]["@fixture/core"], "0.2.4")
        self.assertFalse((self.root / "modules/adapter/CHANGELOG.md").exists())
        self.npm(self.root, "ci")

    def test_upstream_compound_and_released_dependent(self):
        self.pkg("adapter", "1.0.0", dependencies={"@fixture/core": "^0.2.0 || ^1.0.0"})
        self.npm(self.root, "install", "--package-lock-only")
        self.intent("breaking", '"@fixture/core": major')
        self.assertNotIn("adapter ->", self.parity())
        self.npm(self.root, "ci")
        self.pkg("adapter", "1.0.0", dependencies={"@fixture/core": "^1.0.0"})
        self.npm(self.root, "install", "--package-lock-only")
        self.intent("together", '"@fixture/core": patch\n"@fixture/adapter": patch')
        self.parity()
        self.assertEqual(
            load(self.root / "modules/adapter/package.json")["dependencies"][
                "@fixture/core"
            ],
            "^1.0.1",
        )
        self.npm(self.root, "ci")

    def test_sdk_group_rules_and_validation(self):
        self.intent("group", '"@fixture/core": patch')
        path = self.changes / "config.json"
        cfg = load(path)
        first = ["@fixture/core", "@fixture/adapter"]
        second = ["@fixture/adapter", "@fixture/app"]
        for options, error in [
            ({"fixed": [first, second]}, "multiple groups"),
            ({"fixed": [first], "linked": [second]}, "both fixed and linked"),
            ({"updateInternalDependencies": "pizza"}, "updateInternalDependencies"),
        ]:
            write_json(path, {**cfg, **options})
            self.rejected(error)
        write_json(path, {**cfg, "fixed": [first]})
        self.parity()
        self.assertEqual(
            load(self.root / "modules/core/package.json")["version"], "1.0.1"
        )
        self.assertEqual(
            load(self.root / "modules/adapter/package.json")["version"], "1.0.1"
        )
        self.intent("linked", '"@fixture/core": minor')
        write_json(path, {**cfg, "linked": [["@fixture/core", "@fixture/app"]]})
        self.parity()
        self.assertEqual(
            load(self.root / "modules/core/package.json")["version"], "3.2.0"
        )

    def test_invalid_plan_preserves_inputs(self):
        self.intent("mixed", '"seikika": major\n"@fixture/core": minor')
        manifest = self.root / "packages/beta/seikika-package.yaml"
        manifest.write_text("name: beta\nnested:\n  version: 1.0.0\n")
        self.rejected("no version:")
        shutil.copy(FIXTURE / manifest.relative_to(self.root), manifest)
        self.pkg("adapter", "1.0.0", dependencies={"@fixture/core": "latest"})
        self.rejected("unsupported internal npm range")
        self.pkg("adapter", "1.0.0", dependencies={"@fixture/core": "^0.2.0"})
        lock = load(self.root / "package-lock.json")
        lock["packages"]["modules/core"]["version"] = "0.0.0"
        write_json(self.root / "package-lock.json", lock)
        self.rejected("stale package-lock.json")

    def test_unchanged_importer_must_match_lock(self):
        lock = load(self.root / "package-lock.json")
        lock["packages"]["modules/adapter"]["dependencies"]["@fixture/core"] = "0.2.3"
        write_json(self.root / "package-lock.json", lock)
        self.intent("patch", '"@fixture/core": patch')
        self.rejected("stale package-lock.json for @fixture/adapter dependencies")

    def test_pnpm_shorthand_preserves_source_links(self):
        (self.root / "package-lock.json").unlink()
        # pnpm records local workspace links independently of the package versions.
        lock = self.root / "pnpm-lock.yaml"
        lock.write_text(
            "lockfileVersion: '9.0'\nimporters:\n  modules/adapter:\n"
            "    dependencies:\n      '@fixture/core':\n        specifier: workspace:^\n"
            "        version: link:../core\n  modules/app:\n    dependencies:\n"
            "      '@fixture/adapter':\n        specifier: workspace:*\n        version: link:../adapter\n"
            "  modules/core: {}\n"
        )
        initial = lock.read_bytes()
        self.pkg("adapter", "1.0.0", dependencies={"@fixture/core": "workspace:^"})
        self.pkg("app", "3.1.4", dependencies={"@fixture/adapter": "workspace:*"})
        self.intent("break", '"@fixture/core": major')
        self.assertIn("app -> 3.1.5", self.parity())
        self.assertEqual(lock.read_bytes(), initial)
        self.assertEqual(
            load(self.root / "modules/adapter/package.json")["dependencies"][
                "@fixture/core"
            ],
            "workspace:^",
        )

    def test_cargo_version_with_comment_and_later_table(self):
        cargo = self.root / "Cargo.toml"
        cargo.write_text(
            "[workspace.package]\nversion = '0.3.0' # shared version\n"
            '[workspace.metadata.example]\nversion = "5.4.3"\n'
        )
        self.intent("portable", '"actions/demo": patch')
        self.parity()
        self.assertIn("version = '0.3.1' # shared version", cargo.read_text())
        self.assertIn('version = "5.4.3"', cargo.read_text())

    def test_bad_frontmatter_and_unregistered_names(self):
        for line, error in [
            ('"@fixture/core": patch\n"missing": patch', "unknown package"),
            ('"@fixture/core": patch\ngarbage', "invalid YAML"),
            (
                '"@fixture/core": patch\n"@fixture/core": minor',
                "Map keys must be unique",
            ),
            ('"@fixture/core": feature', "Invalid change type"),
            ('"seikika: minor', "Could not parse changeset"),
            ("seikika: minor'", "Could not parse changeset"),
        ]:
            self.intent("bad", line)
            self.rejected(error)


if __name__ == "__main__":
    unittest.main(verbosity=2)
