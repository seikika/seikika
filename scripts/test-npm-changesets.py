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

    def assert_no_sha(self, text):
        # changelog-git adds a short SHA only when the stage lookup finds a commit.
        self.assertNotRegex(text, r"[0-9a-f]{7}: ")
        self.assertNotRegex(text, r"\[[0-9a-f]{7}\]")

    def graph(self, edges, **extra):
        path = self.changes / "config.json"
        write_json(path, {**load(path), "releaseGraph": {"edges": edges, **extra}})

    def test_native_and_cross_ecosystem_cascade(self):
        # A native major/minor cascade reaches an Action, then all portable aliases
        # ship. A release-triggered rule in the reverse direction reaches npm.
        self.graph([
            {"from": "@fixture/app", "to": "actions/demo", "effect": "minor", "reason": "Packages app."},
            {"from": "alpha", "on": "release", "to": "@fixture/core", "effect": "major", "reason": "Consumes bundle."},
            {"from": "actions/demo", "to": "@fixture/core", "effect": "publishAfter", "reason": "Uses published tag."},
        ])
        self.intent("start", '"@fixture/core": minor')
        self.parity()
        plan = load(self.changes / "release-plan.json")
        self.assertEqual(plan["versions"]["@fixture/core"], "1.0.0")
        self.assertEqual(plan["versions"]["seikika"], "0.4.0")
        self.assertEqual(len(plan["versions"]), 4)
        self.assertIn("actions/demo", plan["waves"][0])
        self.assertIn("@fixture/core", plan["waves"][1])
        self.assertEqual(plan["requested"], {"@fixture/core": "minor"})
        self.assertIn("Consumes bundle", (self.root / "modules/core/CHANGELOG.md").read_text())
        changelog = (self.root / "CHANGELOG.md").read_text()
        self.assertIn("- Release dependency changes.\n", changelog)
        self.assert_no_sha(changelog)
        self.assertIn('version = "0.4.0"', (self.root / "Cargo.toml").read_text())
        for name in ("alpha", "beta"):
            text = (
                self.root / "packages" / name / "seikika-package.yaml"
            ).read_text()
            self.assertIn("version: 0.4.0", text)

    def test_embedded_output_bytes_select_rust_and_pin_the_next_comparison(self):
        import hashlib
        output = self.root / "dist"
        output.mkdir()
        asset = output / "ui.js"
        asset.write_bytes(b"old")
        def digest(content):
            return hashlib.sha256(b"ui.js" + bytes([0]) + hashlib.sha256(content).digest()).hexdigest()
        baseline = self.changes / "output-digests.json"
        write_json(baseline, {"ui-bytes": digest(b"old")})
        self.graph([{"from": "ui-bytes", "to": "actions/demo", "effect": "patch", "reason": "Embeds UI."}],
                   outputs={"ui-bytes": "dist"})
        self.intent("docs", '"@fixture/core": patch')
        self.parity()
        self.assertNotIn("seikika", load(self.changes / "release-plan.json")["versions"])
        asset.write_bytes(b"new")
        self.intent("ui-change", '"@fixture/core": patch')
        self.parity()
        plan = load(self.changes / "release-plan.json")
        self.assertEqual(plan["changedOutputs"], ["ui-bytes"])
        self.assertEqual(plan["versions"]["seikika"], "0.3.1")
        self.assertEqual(load(baseline)["ui-bytes"], digest(b"new"))
        self.cli("--check-outputs")
        asset.write_bytes(b"unexpected after rebuilding candidate")
        self.assertIn("differ from the reviewed candidate", self.cli("--check-outputs", success=False).stderr)
        asset.write_bytes(b"new")
        self.intent("next", '"@fixture/core": patch')
        self.parity()
        self.assertEqual(load(self.changes / "release-plan.json")["changedOutputs"], [])

    def test_local_npm_distribution_of_a_rust_binary(self):
        # A wrapper adapter takes the exact binary version from the plan, even on
        # a wrapper-only patch where no new Rust build is selected.
        shutil.copy(SCRIPTS.parent / "rust-toolchain.toml", self.root)
        crate = self.root / "crates/tool"
        (crate / "src").mkdir(parents=True)
        (crate / "Cargo.toml").write_text('[package]\nname="tool"\nversion.workspace=true\nedition="2021"\n')
        (crate / "src/main.rs").write_text('fn main() { println!("{}", env!("CARGO_PKG_VERSION")); }')
        (self.root / "Cargo.toml").write_text('[workspace]\nmembers=["crates/tool"]\nresolver="2"\n[workspace.package]\nversion = "0.3.0"\n')
        config = self.changes / "config.json"
        cfg = load(config)
        cfg["includes"].append({"kind": "cargo-crate", "globs": ["crates/*/Cargo.toml"]})
        write_json(config, cfg)
        self.graph([
            {"from":"tool","on":"release","to":"@fixture/app","effect":"patch","reason":"Ships exact binary."},
            {"from":"tool","to":"@fixture/app","effect":"publishAfter","reason":"Bundle approved executable."},
        ])
        self.intent("rust-only", '"tool": minor')
        self.parity()
        plan = load(self.changes / "release-plan.json")
        binary_version = plan["resolvedVersions"][plan["units"]["tool"]]
        self.assertEqual(binary_version, "0.4.0")
        self.assertEqual(plan["versions"]["@fixture/app"], "3.1.5")
        build = self.work / "target"
        subprocess.run(["cargo", "build", "--offline", "--target-dir", build], cwd=self.root, check=True)
        wrapper = self.root / "modules/app"
        shutil.copy(build / "debug/tool", wrapper / "tool")
        (wrapper / "cli.js").write_text("#!/usr/bin/env node\nrequire('node:child_process').execFileSync(require('node:path').join(__dirname,'tool'), {stdio:'inherit'});\n")
        (wrapper / "cli.js").chmod(0o755)
        write_json(wrapper / "package.json", {**load(wrapper / "package.json"), "bin":{"fixture-cli":"cli.js"}})
        packs = self.work / "packs"
        packs.mkdir()
        for folder in (self.root / "modules").iterdir():
            self.npm(folder, "pack", "--pack-destination", str(packs))
        consumer = self.work / "consumer"
        write_json(consumer / "package.json", {"name":"consumer","private":True})
        self.npm(consumer, "install", *sorted(packs.glob("*.tgz")))
        version = subprocess.check_output([consumer / "node_modules/.bin/fixture-cli", "--version"], text=True)
        self.assertEqual(version.strip(), binary_version)
        self.intent("installer-fix", '"@fixture/app": patch')
        self.parity()
        later = load(self.changes / "release-plan.json")
        self.assertEqual(later["versions"], {"@fixture/app":"3.1.6"})
        self.assertEqual(later["resolvedVersions"]["seikika"], binary_version)

    def test_graph_errors_never_write_partial_outputs(self):
        self.intent("bad", '"actions/demo": patch')
        self.graph([{"from":"alpha","to":"missing","effect":"patch","reason":"Bad endpoint."}])
        self.rejected("unknown release graph endpoint")
        self.graph([{"from":a,"to":b,"effect":"publishAfter","reason":"Needs artifact."}
                    for a,b in [("alpha","beta"),("beta","alpha")]])
        self.rejected("cyclic publication")
        self.graph([], inputs=["alpha"])
        self.rejected("duplicate or invalid graph node")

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
        adapter = load(self.root / "modules/adapter/package.json")
        self.assertEqual(adapter["version"], "1.0.0")
        self.assertEqual(adapter["dependencies"]["@fixture/core"], "^0.2.0")
        self.assertFalse((self.root / "modules/adapter/CHANGELOG.md").exists())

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

    def test_in_range_peer_range_moves_when_both_release(self):
        # Peer flag false rewrites an in-range peer when that package is also
        # released. True would leave ^0.2.0 unchanged.
        self.pkg("adapter", "1.0.0", peerDependencies={"@fixture/core": "^0.2.0"})
        self.npm(self.root, "install", "--package-lock-only")
        self.intent("peers", '"@fixture/core": patch\n"@fixture/adapter": patch')
        self.parity()
        adapter = load(self.root / "modules/adapter/package.json")
        self.assertEqual(adapter["version"], "1.0.1")
        self.assertEqual(adapter["peerDependencies"]["@fixture/core"], "^0.2.4")
        changelog = (self.root / "modules/core/CHANGELOG.md").read_text()
        self.assertIn("- peers\n", changelog)
        self.assert_no_sha(changelog)
        self.npm(self.root, "ci")

    def test_in_range_dev_dependency_stays_without_release(self):
        # A dev range that still matches is left alone when the dependent is
        # not released. An out-of-range dev pin is rewritten without a release
        # by test_upstream_dev_dependency_edit_without_release.
        self.pkg("adapter", "1.0.0", devDependencies={"@fixture/core": "^0.2.0"})
        self.npm(self.root, "install", "--package-lock-only")
        self.intent("fix", '"@fixture/core": patch')
        self.parity()
        adapter = load(self.root / "modules/adapter/package.json")
        self.assertEqual(adapter["version"], "1.0.0")
        self.assertEqual(adapter["devDependencies"]["@fixture/core"], "^0.2.0")
        self.assertFalse((self.root / "modules/adapter/CHANGELOG.md").exists())
        self.assert_no_sha((self.root / "modules/core/CHANGELOG.md").read_text())
        self.npm(self.root, "ci")

    def test_dev_dependency_range_advances_when_both_release(self):
        self.pkg("adapter", "1.0.0", devDependencies={"@fixture/core": "^0.2.0"})
        self.npm(self.root, "install", "--package-lock-only")
        self.intent("together", '"@fixture/core": patch\n"@fixture/adapter": patch')
        self.parity()
        adapter = load(self.root / "modules/adapter/package.json")
        self.assertEqual(adapter["version"], "1.0.1")
        self.assertEqual(adapter["devDependencies"]["@fixture/core"], "^0.2.4")
        self.assert_no_sha((self.root / "modules/adapter/CHANGELOG.md").read_text())
        self.npm(self.root, "ci")

    def test_workspace_protocols_release_only_out_of_range(self):
        # workspace:* is the current exact version, so a patch releases the
        # dependent. workspace:^ and workspace:~ include that patch and do not.
        shutil.rmtree(self.root / "modules/adapter")
        shutil.rmtree(self.root / "modules/app")
        (self.root / "package-lock.json").unlink()
        self.pkg("star", "1.0.0", dependencies={"@fixture/core": "workspace:*"})
        self.pkg("caret", "1.0.0", dependencies={"@fixture/core": "workspace:^"})
        self.pkg("tilde", "1.0.0", dependencies={"@fixture/core": "workspace:~"})
        lock = self.root / "pnpm-lock.yaml"
        lock.write_text(
            "lockfileVersion: '9.0'\n"
            "importers:\n"
            "  modules/caret:\n"
            "    dependencies:\n"
            "      '@fixture/core':\n"
            "        specifier: workspace:^\n"
            "        version: link:../core\n"
            "  modules/core: {}\n"
            "  modules/star:\n"
            "    dependencies:\n"
            "      '@fixture/core':\n"
            "        specifier: workspace:*\n"
            "        version: link:../core\n"
            "  modules/tilde:\n"
            "    dependencies:\n"
            "      '@fixture/core':\n"
            "        specifier: workspace:~\n"
            "        version: link:../core\n"
        )
        initial = lock.read_bytes()
        self.intent("core-patch", '"@fixture/core": patch')
        preview = self.parity()
        self.assertIn("star -> 1.0.1", preview)
        self.assertNotIn("caret ->", preview)
        self.assertNotIn("tilde ->", preview)
        self.assertEqual(lock.read_bytes(), initial)
        star = load(self.root / "modules/star/package.json")
        self.assertEqual(star["version"], "1.0.1")
        self.assertEqual(star["dependencies"]["@fixture/core"], "workspace:*")
        star_log = (self.root / "modules/star/CHANGELOG.md").read_text()
        self.assertIn("Updated dependencies", star_log)
        self.assert_no_sha(star_log)
        for name, spec in (("caret", "workspace:^"), ("tilde", "workspace:~")):
            package = load(self.root / "modules" / name / "package.json")
            self.assertEqual(package["version"], "1.0.0")
            self.assertEqual(package["dependencies"]["@fixture/core"], spec)
            self.assertFalse((self.root / "modules" / name / "CHANGELOG.md").exists())
        self.assertEqual(
            load(self.root / "modules/core/package.json")["version"], "0.2.4"
        )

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
