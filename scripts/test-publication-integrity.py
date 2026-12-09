#!/usr/bin/env python3
"""Run release entry points against a loopback registry with no public writes."""

import base64
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import threading
import unittest
from urllib.parse import unquote

import yaml

ROOT = Path(__file__).resolve().parents[1]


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

    def test_recovered_install_dispatches_and_builds_the_exact_stable_edition(self):
        release = yaml.safe_load((ROOT / ".github/workflows/release.yml").read_text())
        refresh = release["jobs"]["refresh-docs"]
        self.assertEqual(set(refresh["needs"]), {"custom-mise", "recover-host"})
        self.assertEqual(
            refresh["if"], "${{ !cancelled() && needs.custom-mise.result == 'success' }}"
        )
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
        guard = next(
            step["run"] for step in pages["jobs"]["build"]["steps"]
            if step.get("name") == "Verify the Stable edition requested by the release"
        )
        inventory = self.work / "inventory.json"
        inventory.write_text(json.dumps({"format": 1, "releases": [{
            "version": "0.9.0", "revision": sha, "packages": [],
            "binaries": ["seikika-cli", "seikika-connector-workspace",
                         "seikika-connector-runner", "seikika-connector-assessments"],
        }]}))
        env["SEIKIKA_DOCS_RELEASES"] = str(inventory)
        env["RELEASE_RUN"] = "123"
        for revision, status in [(sha, 0), ("b" * 40, 1), ("", 1)]:
            result = subprocess.run(
                ["bash", "-ec", guard], cwd=ROOT,
                env={**env, "RELEASE_SHA": revision}, capture_output=True, text=True,
            )
            self.assertEqual(result.returncode, status, result.stderr)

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
        for name in ("ui", "astro-report"):
            self.tarball(name, b"module.exports = 1")
        tools = self.work / "scripts/release"
        tools.mkdir(parents=True)
        (self.work / ".changeset").mkdir()
        for folder, name in [("ui-kit", "ui"), ("report-ui", "astro-report")]:
            local = self.work / "npm" / folder
            local.mkdir(parents=True)
            (local / "package.json").write_text(json.dumps({"name": "@seikika/"+name, "version":"1.0.0"}))
        for name in ["impact", "prerequisites", "publication", "publish-npm"]:
            shutil.copy(ROOT / f"scripts/release/{name}.ts", tools)
        shutil.copy(ROOT / ".changeset/config.json", self.work / ".changeset/config.json")
        (self.work / ".changeset/release-plan.json").write_text(json.dumps({
            "artifacts": ["@seikika/ui", "@seikika/astro-report"],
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
