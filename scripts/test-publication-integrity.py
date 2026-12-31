#!/usr/bin/env python3
"""Run release entry points against a loopback registry with no public writes."""

import base64
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import io
import json
import runpy
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import threading
import unittest
from urllib.parse import unquote

import tomllib
from unittest.mock import patch

import prepared_dist
import yaml

ROOT = Path(__file__).resolve().parents[1]


def sql_result(passed, **overrides):
    row = dict(subject="probe", standard="installed", passed=passed, outcome="pass" if passed else "fail")
    report = {"rows": [row], "incomplete": False, "http_reads": 0, **overrides}
    return subprocess.CompletedProcess([], 0 if passed else 1, stdout=json.dumps(report))


class PreparedArchives(unittest.TestCase):
    def test_github_metadata_on_windows(self):
        # The v0.16.0 lookup failed before selecting a run because even the
        # repository description travels in GitHub's UTF-8 response.
        response = '{"repository":{"description":"正規化 - せいきか"}}'.encode("utf-8")

        def gh(args, *, text=False, encoding=None):
            self.assertEqual(args[:2], ("gh", "api"))
            if text or encoding:
                return response.decode(encoding or "cp1252")
            return response

        with patch.object(subprocess, "check_output", gh):
            self.assertEqual(prepared_dist.api("runs")["repository"]["description"], "正規化 - せいきか")

    def test_untrusted_runs_and_different_artifacts(self):
        source = dict(full_name=prepared_dist.REPO)
        run = dict(id=42, event="push", head_sha="base", head_branch="main",
                   repository=source, head_repository=source, run_attempt=1,
                   path=".github/workflows/version-packages.yml",
                   status="completed", conclusion="success")
        artifact = dict(id=17, name="prepared-tip-machine-target", expired=False,
                        digest="sha256:" + "a"*64, workflow_run=run)
        with patch.dict(os.environ, TARGET="target", DIST_RUNNER="machine"), patch.object(
            prepared_dist, "api", return_value=dict(total_count=1, artifacts=[artifact])
        ):
            def select(*rows):
                return prepared_dist.select("base", "tip", rows)

            self.assertEqual(select(run), (42, 17))
            self.assertIsNone(select(run, run))
            for change in (dict(event="pull_request"), dict(head_sha="stale"),
                           dict(head_repository={"full_name": "fork/repo"}),
                           dict(conclusion="failure"), dict(run_attempt=2),
                           dict(path="elsewhere"), dict(head_branch="feature")):
                self.assertIsNone(select(run | change))
            artifact["name"] = "prepared-different-machine-target"
            with self.assertRaises(SystemExit):
                select(run)
            with patch.object(prepared_dist, "git", side_effect=["base tip", "base", "a", "b"]), \
                    patch.dict(os.environ, GITHUB_REPOSITORY=prepared_dist.REPO):
                self.assertIsNone(prepared_dist.lookup())

    def test_archive_inventory_and_byte_integrity(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            directory = root / "target/distrib"
            directory.mkdir(parents=True)
            name = "seikika-target.tar.xz"
            archive = directory / name
            archive.write_bytes(b"hello")
            digest = hashlib.sha256(archive.read_bytes()).hexdigest()
            checksum = name + ".sha256"
            (directory / checksum).write_text(digest + " *" + name)
            item = dict(kind="executable-zip", target_triples=["target"], checksums=dict(sha256=digest))
            plan = dict(announcement_tag="v1.0.0", dist_version="1", artifacts={name: item},
                        upload_files=[name, checksum])
            (root / "dist-manifest.json").write_text(json.dumps(plan))
            verify = prepared_dist.verify
            verify(root, "target", "v1.0.0", plan)
            with self.assertRaises(SystemExit):
                verify(root, "target", "v1.0.1", plan)
            with self.assertRaises(SystemExit):
                verify(root, "other", "v1.0.0", plan)
            with self.assertRaises(SystemExit):
                verify(root, "target", "v1.0.0", plan | {"artifacts": {}})
            archive.write_bytes(b"changed")
            with self.assertRaisesRegex(SystemExit, "digest"):
                verify(root, "target", "v1.0.0", plan)
            archive.unlink()
            with self.assertRaisesRegex(SystemExit, "missing"):
                verify(root, "target", "v1.0.0", plan)

    def test_windows_partitions_cover_the_same_installs(self):
        smoke = runpy.run_path(str(ROOT / "scripts/check-crates-release.py"))
        tools = ["seikika-facts"]
        for legacy in (False, True):
            for tokei in (False, True):
                groups = smoke["groups"](tokei, legacy)
                expected = smoke["BINARIES"] + (["seikika-connector-workspace"] if legacy else tools)
                if tokei:
                    expected.append("seikika-connector-tokei")
                self.assertCountEqual(groups["all"], expected)
                self.assertCountEqual(groups["portal"] + groups["independent"], expected)
                self.assertEqual(groups["portal"], groups["cli"] + groups["tools"])
                self.assertIn("seikika-cli", groups["portal"])
                if legacy:
                    self.assertIn("seikika-connector-workspace", groups["portal"])
                else:
                    self.assertIn("seikika-connector-runner", groups["portal"])
                    self.assertIn("seikika-facts", groups["portal"])
                self.assertCountEqual(groups["stdio"] + groups["scim"], groups["independent"])
                self.assertEqual(groups["scim"], ["seikika-connector-scim"])

    def test_connector_install_checks_each_native_entry_point(self):
        smoke = runpy.run_path(str(ROOT / "scripts/check-crates-release.py"))
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / "rust-toolchain.toml").write_text('[toolchain]\nchannel = "stable"')
            for group in ("stdio", "scim", "independent", "portal"):
                binaries = smoke["groups"](False)[group]
                for resolution in ("fresh", "locked"):
                    checked = []

                    def run(command, **kwargs):
                        if command[0] == "cargo":
                            self.assertEqual(command[:4], ["cargo", "install", "--registry", "crates-io"])
                            self.assertEqual("--locked" in command, resolution == "locked")
                            self.assertIn("=1.2.3", command)
                            self.assertEqual(command[-len(binaries):], binaries)
                            return
                        binary = command[0].stem
                        checked.append(binary)
                        if binary == "seikika-connector-scim":
                            return subprocess.CompletedProcess(command, 2, stderr="usage: seikika-connector-scim --seikika")
                        registration = dict(type="register", version="1.2.3", connector=binary.removeprefix("seikika-connector-"))
                        return subprocess.CompletedProcess(command, 0, stdout=json.dumps(registration))

                    install = smoke["smoke_registry"]
                    with patch("subprocess.run", side_effect=run), patch.dict(
                        install.__globals__, exercise_portal=lambda *args: checked.append("portal")
                    ):
                        install("1.2.3", resolution, False, folder, folder, group)
                    if group == "portal":
                        self.assertEqual(checked, ["seikika-connector-runner", "portal"])
                    else:
                        self.assertCountEqual(checked, binaries)
                stale = json.dumps(dict(type="register", connector="runner", version="1.2.2"))
                with patch("subprocess.run", return_value=subprocess.CompletedProcess([], 0, stdout=stale, stderr="")):
                    with self.assertRaises(SystemExit):
                        smoke["check_registrations"]("1.2.3", folder, "", folder, {}, binaries)

    def test_split_install_exercises_real_binary_paths_and_rejects_missing_tools(self):
        smoke = runpy.run_path(str(ROOT / "scripts/check-crates-release.py"))
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / "rust-toolchain.toml").write_text('[toolchain]\nchannel = "stable"')
            def install(command, cwd, env, check):
                self.assertIn("--locked", command)
                self.assertIn("=1.2.3", command)
                out = Path(command[command.index("--root") + 1]) / "bin"
                out.mkdir(parents=True)
                for name in command[command.index("--locked") + 1:]:
                    (out / ("seikika" if name == "seikika-cli" else name)).touch()
            for group in ("cli", "tools"):
                with patch("subprocess.run", side_effect=install):
                    smoke["smoke_registry"]("1.2.3", "locked", False, folder / ("build-" + group),
                                            folder, group, folder / group)
            verify = smoke["exercise_portal"]
            with self.assertRaisesRegex(SystemExit, "Missing portal binary"):
                verify("1.2.3", folder / "cli", folder, folder, False, {})
            shutil.copytree(folder / "tools", folder / "cli", dirs_exist_ok=True)
            results = [sql_result(1), sql_result(0), None, None]
            with patch("subprocess.check_output", return_value="seikika 1.2.3"), patch("subprocess.run", side_effect=results) as calls:
                verify("1.2.3", folder / "cli", folder, folder, False, {})
                self.assertEqual(calls.call_count, 4)
                cli = folder / "cli/seikika"
                for call, decision in zip(calls.call_args_list[:2], (1, 0)):
                    query = f"SELECT 'probe' AS subject, {decision} AS passed"
                    self.assertEqual(call.args[0], [cli, "sql", "--budget", "0", "--standard", "installed", query])
                self.assertEqual(calls.call_args_list[2].args[0][:2], [cli, "validate"])
                self.assertIn(folder / "cli/seikika-connector-runner", calls.call_args.args[0])

    def test_sql_smoke_skips_old_versions_and_rejects_unreliable_verdicts(self):
        check = runpy.run_path(str(ROOT / "scripts/check-crates-release.py"))["check_installed_sql"]
        with patch("subprocess.run") as run:
            check("seikika", "0.21.0", ROOT)
            run.assert_not_called()
        for results, message in [
            ([sql_result(1), sql_result(1)], "Expected SQL fail exit 1"),
            ([sql_result(1, rows=[])], "unexpected pass result"),
            ([sql_result(1, incomplete=True)], "unexpected pass result"),
            ([sql_result(1), sql_result(0, http_reads=1)], "unexpected fail result"),
        ]:
            with self.subTest(results=results), patch("subprocess.run", side_effect=results):
                with self.assertRaisesRegex(SystemExit, message):
                    check("seikika", "0.22.0", ROOT)

    def test_workflow_edits_wait_for_the_exact_main_tag(self):
        ci = yaml.safe_load((ROOT / ".github/workflows/ci.yml").read_text())
        steps = ci["jobs"]["rust-self-portal"]["steps"]
        guard, = [step["run"] for step in steps if step.get("name", "").startswith("Hold workflow edits")]
        def git(cwd, *args):
            subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.com", *args],
                           cwd=cwd, check=True, capture_output=True)

        # workflow edited, tag on the remote, remote present, exit status, message
        for edited, tag, reachable, ok, message in [
            (True, "v0.17.0", True, True, ""),
            (True, "v0.17.01", True, False, "Main awaits v0.17.0"),
            (True, "x/refs/tags/v0.17.0", True, False, "Main awaits v0.17.0"),
            (False, "v0.17.01", True, True, ""),
            (True, "v0.17.0", False, False, ""),
        ]:
            with self.subTest(edited=edited, tag=tag, reachable=reachable), tempfile.TemporaryDirectory() as tmp:
                main, pr = Path(tmp, "o/r.git"), Path(tmp, "pr")
                main.mkdir(parents=True)
                git(main, "init", "-q", "-b", "main")
                (main / "Cargo.toml").write_text('[workspace.package]\nversion = "0.16.0"\n')
                git(main, "add", ".")
                git(main, "commit", "-qm", "old")
                git(tmp, "clone", "-q", str(main), str(pr))
                # Main moves on after the pull request's checkout was made.
                (main / "Cargo.toml").write_text('[workspace.package]\nversion = "0.17.0"\n')
                git(main, "commit", "-qam", "release")
                git(main, "tag", tag)
                change = pr / (".github/workflows/ci.yml" if edited else "README.md")
                change.parent.mkdir(parents=True, exist_ok=True)
                change.write_text("changed")
                git(pr, "add", ".")
                git(pr, "commit", "-qm", "change")
                env = dict(os.environ, GITHUB_REPOSITORY="o/r" if reachable else "o/missing", GIT_CONFIG_COUNT="1",
                           GIT_CONFIG_KEY_0=f"url.{tmp}/.insteadOf", GIT_CONFIG_VALUE_0="https://github.com/")
                result = subprocess.run(["bash", "-c", guard], cwd=pr, env=env, capture_output=True, text=True)
                self.assertEqual(result.returncode == 0, ok, result.stderr)
                self.assertIn(message, result.stdout)
                self.assertEqual("Main awaits" in result.stdout, bool(message))

    def test_parallel_work_cannot_authorize_publication(self):
        workflows = ROOT / ".github/workflows"
        jobs = yaml.safe_load((workflows / "publish-crates.yml").read_text())["jobs"]
        for action in ("package", "image-rehearsal"):
            self.assertEqual(jobs[action]["needs"], "prepare")
            self.assertEqual(set(jobs[action]["permissions"].values()), {"read"})
        self.assertIn({"lane": "portable"}, [step.get("with") for step in jobs["gate"]["steps"]])
        for action in ("publish", "registry-smoke", "release-tag"):
            self.assertIn("gate", jobs[action]["needs"])
            self.assertIn("needs.gate.result == 'success'", jobs[action]["if"])
        self.assertIn("needs.image-rehearsal.result == 'success'", jobs["publish"]["if"])
        self.assertIn("needs.registry-smoke.result == 'success'", jobs["release-tag"]["if"])
        build = yaml.safe_load((workflows / "version-packages.yml").read_text())["jobs"]["prepare"]
        self.assertEqual(build["permissions"], {"contents": "read"})
        self.assertIn("github.event_name == 'push'", build["if"])
        targets = [entry["target"] for entry in build["strategy"]["matrix"]["include"]]
        config = tomllib.loads((ROOT / "dist-workspace.toml").read_text())
        self.assertCountEqual(targets, config["dist"]["targets"])


class Registry(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def reply(self, status, data):
        body = json.dumps(data).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        path = unquote(self.path)
        if path not in self.server.records:
            self.reply(404, {"error": "not found"})
        else:
            self.reply(200, self.server.records[path])

    def do_PUT(self):
        doc = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        name = doc["name"]
        if name == self.server.interrupt:
            self.reply(403, {"error": "temporary publication refusal"})
            return
        (version,) = doc["versions"]
        path = f"/{name}/{version}"
        if path in self.server.records:
            self.reply(409, {"error": "already published"})
            return
        (attachment,) = doc["_attachments"].values()
        data = base64.b64decode(attachment["data"], validate=True)
        digest = "sha512-" + base64.b64encode(hashlib.sha512(data).digest()).decode()
        self.server.records[path] = {
            "name": name,
            "version": version,
            "dist": {"integrity": digest},
        }
        self.server.uploads.append(name)
        self.reply(201, {"ok": True})


class PublicationIntegrity(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.work = Path(directory.name)
        registry = ThreadingHTTPServer(("127.0.0.1", 0), Registry)
        self.addCleanup(registry.server_close)
        threading.Thread(target=registry.serve_forever, daemon=True).start()
        self.addCleanup(registry.shutdown)
        self.registry = registry
        registry.records = {}
        registry.uploads = []
        registry.interrupt = None
        self.url = f"http://127.0.0.1:{registry.server_port}"
        self.output = self.work / "output"
        self.env = {
            **{
                key: value
                for key, value in os.environ.items()
                if not key.lower().startswith("npm_config_")
            },
            "RUNNER_TEMP": str(self.work),
            "GITHUB_OUTPUT": str(self.output),
            "npm_config_userconfig": str(self.work / "npmrc"),
            "npm_config_globalconfig": str(self.work / "globalrc"),
            "npm_config_cache": str(self.work / "cache"),
        }
        for key in (
            "NPM_TOKEN",
            "NODE_AUTH_TOKEN",
            "ACTIONS_ID_TOKEN_REQUEST_URL",
            "ACTIONS_ID_TOKEN_REQUEST_TOKEN",
        ):
            self.env.pop(key, None)
        (self.work / "npmrc").write_text(
            f"@seikika:registry={self.url}\n//127.0.0.1:{registry.server_port}/:_authToken=local-test\n"
        )

    def command(self, args, success=True):
        self.output.write_text("")
        result = subprocess.run(
            args, cwd=self.work, env=self.env, text=True, capture_output=True
        )
        self.assertEqual(result.returncode == 0, success, result.stderr + result.stdout)
        return result

    def tarball(self, name, content):
        directory = self.work / "npm-packages"
        directory.mkdir(exist_ok=True)
        with tarfile.open(directory / f"seikika-{name}-1.0.0.tgz", "w:gz") as tar:
            manifest = json.dumps(
                {"name": f"@seikika/{name}", "version": "1.0.0"}
            ).encode()
            for path, data in [
                ("package/package.json", manifest),
                ("package/index.js", content),
            ]:
                entry = tarfile.TarInfo(path)
                entry.size = len(data)
                tar.addfile(entry, io.BytesIO(data))

    def test_early_docs_preparation_waits_for_the_exact_stable_edition(self):
        release = yaml.safe_load((ROOT / ".github/workflows/release.yml").read_text())
        refresh = release["jobs"]["refresh-docs"]
        self.assertEqual(set(refresh["needs"]), {"plan", "recover-host"})
        self.assertEqual(refresh["permissions"], {"actions": "write"})
        self.assertIn("needs.recover-host.result == 'success'", refresh["if"])
        self.assertIn("needs.plan.result == 'success'", refresh["if"])
        self.assertIn("announcement_is_prerelease", refresh["if"])
        dispatch = refresh["steps"][0]
        self.assertEqual(
            dispatch["env"]["RELEASE_SHA"],
            "${{ needs.recover-host.outputs.sha || github.sha }}",
        )
        sha = "a" * 40
        env = {
            **self.env,
            "GITHUB_REPOSITORY": "seikika/seikika",
            "GITHUB_RUN_ID": "123",
            "RELEASE_SHA": sha,
        }
        fake = self.work / "gh"
        fake.write_text('#!/bin/sh\nprintf "%s\\n" "$@"\n')
        fake.chmod(0o755)
        env["PATH"] = f"{self.work}{os.pathsep}{env['PATH']}"
        args = subprocess.check_output(
            ["bash", "-ec", dispatch["run"]], env=env, text=True
        ).splitlines()
        self.assertEqual(args, [
            "workflow", "run", "pages.yml", "--repo", "seikika/seikika", "--ref", "main",
            "-f", "release_run=123", "-f", f"release_sha={sha}",
        ])
        pages = yaml.safe_load((ROOT / ".github/workflows/pages.yml").read_text())
        steps = pages["jobs"]["build"]["steps"]
        commands = [step.get("run") for step in steps]
        order = [
            "mise run build:docs:inputs",
            "mise run check:docs:installers",
            "mise run docs:release-inventory",
            "mise run build:docs:editions",
            "mise run test:docs-simulators ::: test:published-ui",
        ]
        indices = [commands.index(cmd) for cmd in order]
        self.assertEqual(indices, sorted(indices))
        self.assertTrue(all(commands.count(cmd) == 1 for cmd in order))
        gate, guard = (steps[i] for i in indices[1:3])
        self.assertFalse(gate.get("continue-on-error"))
        self.assertEqual(gate["if"], "inputs.release_run != '' || inputs.release_sha != ''")
        for field in ("RELEASE_RUN", "RELEASE_SHA"):
            self.assertEqual(gate["env"][field], guard["env"][field])
        scripts = json.loads((ROOT / "npm/site/package.json").read_text())["scripts"]
        self.assertEqual(scripts["build"], "pnpm run build:inputs && pnpm run build:editions")
        self.assertIn("build-storybook", scripts["build:inputs"])
        self.assertIn("build-docs-channels.mjs", scripts["build:editions"])
        self.assertEqual(guard["run"], "mise run docs:release-inventory")
        self.assertEqual(guard["env"]["RELEASE_RUN"], "${{ inputs.release_run }}")
        self.assertEqual(guard["env"]["RELEASE_SHA"], "${{ inputs.release_sha }}")

    def test_npm_partial_upload_retry_and_version_collision(self):
        workflow = yaml.safe_load(
            (ROOT / ".github/workflows/publish-npm.yml").read_text()
        )
        upload = next(
            step["run"]
            for step in workflow["jobs"]["publish"]["steps"]
            if step.get("id") == "upload"
        )
        # Only substitute the origin in the actual workflow. npm and curl are real.
        self.assertIn("--registry=https://registry.npmjs.org", upload)
        command = [
            "bash",
            "-euo",
            "pipefail",
            "-c",
            upload.replace("https://registry.npmjs.org", self.url),
        ]
        self.env["npm_config_registry"] = self.url
        self.env["APPROVED_PACKAGES"] = "ui astro-report"
        for name in ("ui", "astro-report", "connector"):
            self.tarball(name, b"module.exports = 1")
        tools = self.work / "scripts/release"
        tools.mkdir(parents=True)
        (self.work / ".changeset").mkdir()
        for folder, name in [("npm/ui-kit", "ui"), ("npm/report-ui", "astro-report"),
                             ("extensions/connectors/node", "connector")]:
            local = self.work / folder
            local.mkdir(parents=True)
            (local / "package.json").write_text(json.dumps({"name": "@seikika/"+name, "version":"1.0.0"}))
        for name in ["impact", "prerequisites", "publication", "publish-npm"]:
            shutil.copy(ROOT / f"scripts/release/{name}.ts", tools)
        shutil.copy(ROOT / ".changeset/config.json", self.work / ".changeset/config.json")
        (self.work / ".changeset/release-plan.json").write_text(json.dumps({
            "artifacts": ["@seikika/ui", "@seikika/astro-report", "@seikika/connector"],
            "prerequisites": [{"from": "@seikika/ui", "to": "@seikika/astro-report"}],
        }))
        reviewed = self.work / "npm/ui-kit/package.json"
        original = reviewed.read_text()
        reviewed.write_text(json.dumps({"name":"@seikika/ui","version":"1.0.1"}))
        self.assertIn("reviewed manifest", self.command(command, success=False).stderr)
        self.assertEqual(self.registry.uploads, [])
        reviewed.write_text(original)
        # A known conflict in the second package must stop the first upload.
        key = "/@seikika/astro-report/1.0.0"
        self.registry.records[key] = {
            "name": "@seikika/astro-report",
            "version": "1.0.0",
            "dist": {"integrity": "different"},
        }
        self.command(command, success=False)
        self.assertEqual(self.registry.uploads, [])
        del self.registry.records[key]
        self.registry.interrupt = "@seikika/astro-report"
        self.command(command, success=False)
        self.assertEqual(self.registry.uploads, ["@seikika/ui"])
        self.registry.interrupt = None
        self.command(command)
        self.command(command)
        self.assertEqual(
            self.registry.uploads, ["@seikika/ui", "@seikika/astro-report"]
        )
        self.tarball("ui", b"module.exports = 2")
        result = self.command(command, success=False)
        self.assertIn("differs from the verified tarball", result.stderr)
        self.assertEqual(len(self.registry.uploads), 2)
        self.env["APPROVED_PACKAGES"] = "astro-report"
        self.command(command)
        self.env["APPROVED_PACKAGES"] = "connector"
        self.command(command)
        self.command(command)
        self.assertEqual(self.registry.uploads.count("@seikika/connector"), 1)

    def test_crates_partial_index_collision_yank_and_final_verification(self):
        shutil.copyfile(ROOT / "rust-toolchain.toml", self.work / "rust-toolchain.toml")
        dependencies = {
            "seikika-cli": ('dependencies', 'seikika-middle', 'seikika-middle'),
            "seikika-middle": ('target.\'cfg(unix)\'.dev-dependencies', 'seikika-test', 'aliased-test'),
            "seikika-test": ('build-dependencies', 'seikika-base', 'seikika-base'),
            "seikika-base": None,
        }
        for package, dependency in dependencies.items():
            directory = self.work / package
            (directory / "src").mkdir(parents=True)
            (directory / "src/lib.rs").touch()
            manifest = f'[package]\nname="{package}"\nversion="1.0.0"\nedition="2021"\n'
            if dependency:
                section, member, alias = dependency
                manifest += f'[{section}]\n{alias}={{package="{member}",path="../{member}",version="1.0.0"}}\n'
            (directory / "Cargo.toml").write_text(manifest)
        (self.work / "Cargo.toml").write_text(
            '[workspace]\nmembers=' + json.dumps(list(dependencies)) + '\nresolver="2"\n'
        )
        self.env["CARGO_TARGET_DIR"] = str(self.work / "target")
        self.command(["cargo", "generate-lockfile", "--offline"])
        self.command(
            [
                "cargo",
                "package",
                "--workspace",
                "--offline",
                "--locked",
                "--no-verify",
                "--allow-dirty",
            ]
        )
        # Route only the canonical sparse index to this server.
        real_curl = shutil.which("curl")
        wrapper = self.work / "curl"
        wrapper.write_text(
            '#!/usr/bin/env bash\nset -eu\nargs=("$@")\nurl=${args[-1]}\n'
            '[[ "$url" == https://index.crates.io/* ]]\n'
            'args[-1]="$LOCAL_INDEX/${url#https://index.crates.io/}"\nexec "$REAL_CURL" "${args[@]}"\n'
        )
        wrapper.chmod(0o755)
        self.env.update(
            LOCAL_INDEX=self.url,
            REAL_CURL=real_curl,
            PATH=str(self.work) + os.pathsep + self.env["PATH"],
        )
        command = ["node", ROOT / "scripts/release/crate-index.ts"]
        for name in ("seikika-cli", "seikika-middle", "seikika-base"):
            self.registry.records["/se/ik/" + name] = {
                "name": name, "vers": "0.9.0", "cksum": "0" * 64, "yanked": False,
            }
        self.command([*command, "plan"])
        fields = dict(
            line.split("=", 1) for line in self.output.read_text().splitlines()
        )
        self.assertEqual(fields["packages"], "--package seikika-base")
        self.assertEqual(fields["first_uploads"], "seikika-test")
        self.assertEqual(set(fields["deferred"].split()), {"seikika-cli", "seikika-middle"})
        self.env["RELEASE_ARCHIVES"] = fields["archives"]
        current_records = {}
        for name, expected in json.loads(fields["archives"]).items():
            path = self.work / f"target/package/{name}-1.0.0.crate"
            self.assertEqual(
                expected["sha256"], hashlib.sha256(path.read_bytes()).hexdigest()
            )
            current_records["/se/ik/" + name] = {
                "name": name,
                "vers": "1.0.0",
                "cksum": expected["sha256"],
                "yanked": False,
            }
        workflow = yaml.safe_load(
            (ROOT / ".github/workflows/publish-crates.yml").read_text()
        )
        steps = {
            step["name"]: step["run"]
            for step in workflow["jobs"]["package"]["steps"]
            if "name" in step and "run" in step
        }
        record_inventory = ["bash", "-e", "-c", steps["Record verified crate inventory"]]
        match_inventory = ["bash", "-e", "-c", steps["Match the original crate inventory"]]
        self.command(record_inventory)
        inventory = self.work / "crate-release-checksums.sha256"
        original = self.work / "original-crates" / inventory.name
        original.parent.mkdir()
        shutil.copyfile(inventory, original)
        self.command(match_inventory)

        for name in ("seikika-base", "seikika-test"):
            self.registry.records["/se/ik/" + name] = current_records["/se/ik/" + name]
        self.command([*command, "plan"])
        fields = dict(line.split("=", 1) for line in self.output.read_text().splitlines())
        self.assertEqual(set(fields["packages"].split()[1::2]), {"seikika-cli", "seikika-middle"})
        self.assertEqual(fields["first_uploads"], "")
        self.assertEqual(fields["deferred"], "")

        # The index cannot verify unreleased archives. Change the gzip mtime
        # while leaving the normalized manifest and the publication plan intact.
        cli = self.work / "target/package/seikika-cli-1.0.0.crate"
        approved = cli.read_bytes()
        changed = bytearray(approved)
        changed[4] ^= 1
        cli.write_bytes(changed)
        self.command([*command, "plan"])
        changed_fields = dict(line.split("=", 1) for line in self.output.read_text().splitlines())
        self.assertEqual(changed_fields["packages"], fields["packages"])
        self.env["RELEASE_ARCHIVES"] = changed_fields["archives"]
        self.command(record_inventory)
        self.assertIn("seikika-cli-1.0.0.crate", self.command(match_inventory, success=False).stdout)
        cli.write_bytes(approved)
        omitted = json.loads(fields["archives"])
        del omitted["seikika-cli"]
        self.env["RELEASE_ARCHIVES"] = json.dumps(omitted)
        self.command(record_inventory)
        self.command(match_inventory, success=False)
        self.env["RELEASE_ARCHIVES"] = fields["archives"]
        self.command(record_inventory)
        self.command(match_inventory)

        self.registry.records.update(current_records)
        record = self.registry.records.pop("/se/ik/seikika-test")
        self.command([*command, "plan"])
        self.assertIn("packages=\nfirst_uploads=seikika-test\ndeferred=\n", self.output.read_text())
        self.command([*command, "verify"], success=False)
        self.registry.records["/se/ik/seikika-test"] = record
        self.command([*command, "verify"])
        for override in ({"yanked": True}, {"cksum": "f" * 64}):
            self.registry.records["/se/ik/seikika-test"] = {**record, **override}
            for mode in ("plan", "verify"):
                result = self.command([*command, mode], success=False)
                self.assertIn("yanked or differs", result.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
