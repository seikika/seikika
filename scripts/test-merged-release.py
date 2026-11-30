#!/usr/bin/env python3
"""Exercise the post-merge entry points without registry credentials or real dispatches."""

import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
REPO = "seikika/seikika"
BRANCH = "changeset-release/version-packages"


class MergedRelease(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.work = Path(directory.name)
        self.root = self.work / "repo"
        self.root.mkdir()
        self.calls = self.work / "calls"
        self.output = self.work / "output"
        self.event = self.work / "event"
        self.env = {
            **os.environ,
            "PATH": str(self.work) + os.pathsep + os.environ["PATH"],
            "CALLS": str(self.calls),
            "GITHUB_REPOSITORY": REPO,
            "GITHUB_REF": "refs/heads/main",
            "GITHUB_EVENT_NAME": "push",
            "GITHUB_EVENT_PATH": str(self.event),
            "GITHUB_OUTPUT": str(self.output),
            "CI_RESULT": "success",
            "DIST_RUNS": "[]",
        }
        gh = self.work / "gh"
        gh.write_text("""#!/bin/sh
echo "$*" >> "$CALLS"
case "$1 $2" in
  'api --paginate') case "$*" in
    *'/jobs?'*) cat "$JOBS" ;;
    *) cat "$PULLS" ;; esac ;;
  'api repos/seikika/seikika/actions/runs/12') cat "$SOURCE_RUN" ;;
  'run list') case "$*" in
    *ci.yml*) printf '[{"status":"completed","conclusion":"%s","url":"ci"}]' "$CI_RESULT" ;;
    *release.yml*) echo "$DIST_RUNS" ;;
    *) exit 2 ;; esac ;;
  'auth setup-git'|'workflow run') exit 0 ;;
  *) exit 2 ;;
esac
""")
        gh.chmod(0o755)
        self.git("init", "-b", "main")
        self.git("config", "user.name", "Fixture")
        self.git("config", "user.email", "fixture@example.invalid")
        changes = self.root / ".changeset"
        changes.mkdir()
        (changes / "change.md").write_text('---\n"seikika": minor\n---\n\nRelease\n')
        self.manifests()
        self.commit("Base")
        self.git("switch", "-c", BRANCH)

    def git(self, *args):
        return subprocess.check_output(
            ["git", *args], cwd=self.root, text=True, stderr=subprocess.PIPE
        ).strip()

    def commit(self, subject):
        self.git("add", ".")
        self.git("commit", "-m", subject)

    def manifests(self, cargo="0.2.1", ui="0.1.2", report="0.1.2"):
        (self.root / "Cargo.toml").write_text(
            f'[workspace.package]\nversion = "{cargo}"\n'
        )
        for folder, name, version in [
            ("ui-kit", "ui", ui),
            ("report-ui", "astro-report", report),
        ]:
            path = self.root / "npm" / folder / "package.json"
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(
                json.dumps({"name": "@seikika/" + name, "version": version})
            )

    def merge(self, mode="--no-ff", consume=True, extra_commit=False, **versions):
        base = self.git("rev-parse", "main")
        self.manifests(**versions)
        if consume:
            (self.root / ".changeset/change.md").unlink()
        self.commit("Version packages")
        if extra_commit:
            (self.root / "review-note").write_text("Confirmed release assessment")
            self.commit("Complete release review")
        self.git("switch", "main")
        self.git("merge", mode, "--no-edit", BRANCH)
        if mode == "--squash":
            self.git("commit", "-m", "Reviewed version changes")
        self.sha = self.git("rev-parse", "HEAD")
        self.env["GITHUB_SHA"] = self.sha
        self.event.write_text(json.dumps({"after": self.sha, "before": base}))
        self.pr = {
            "base": {"repo": {"full_name": REPO}, "ref": "main"},
            "head": {"repo": {"full_name": REPO}, "ref": BRANCH},
            "merged_at": "2026-11-30T01:02:03Z",
            "merge_commit_sha": self.sha,
        }
        self.pulls()

    def pulls(self):
        path = self.work / "pulls"
        path.write_text(json.dumps(self.pr) + "\n")
        self.env["PULLS"] = str(path)

    def gate(self, lane, ok=True):
        self.output.write_text("")
        result = subprocess.run(
            ["node", SCRIPTS / "release/merged.ts", lane],
            cwd=self.root,
            env=self.env,
            text=True,
            capture_output=True,
        )
        self.assertEqual(result.returncode == 0, ok, result.stderr)
        return dict(line.split("=", 1) for line in self.output.read_text().splitlines())

    def test_mixed_exact_merge_and_failed_ci(self):
        self.merge(cargo="0.3.0", ui="0.2.0", report="0.2.0")
        self.assertEqual(
            self.gate("npm"),
            {"selected": "ui astro-report", "tag": "", "publish": "true"},
        )
        self.assertEqual(
            self.gate("portable"),
            {"selected": "portable", "tag": "v0.3.0", "publish": "true"},
        )
        self.assertIn(f"--commit {self.sha} --event push", self.calls.read_text())
        self.env["CI_RESULT"] = "failure"
        self.assertEqual(self.gate("portable", False), {})
        self.env["GITHUB_SHA"] = self.git("rev-parse", "HEAD^")
        self.assertEqual(self.gate("npm", False), {})

    def test_npm_only_squash_and_wrong_pr(self):
        self.merge("--squash", report="0.1.3")
        self.assertEqual(self.gate("npm")["selected"], "astro-report")
        self.assertEqual(self.gate("portable")["publish"], "false")
        self.pr["head"]["repo"]["full_name"] = "fork/seikika"
        self.pulls()
        self.assertEqual(self.gate("npm")["publish"], "false")
        self.pr["head"] = {"ref": "feature", "repo": {"full_name": REPO}}
        self.pulls()
        self.assertEqual(self.gate("npm")["publish"], "false")

    def test_portable_only_fast_forward(self):
        self.merge("--ff-only", cargo="0.3.0", extra_commit=True)
        self.assertEqual(self.gate("npm")["publish"], "false")
        self.assertEqual(self.gate("portable")["tag"], "v0.3.0")

    def test_no_consumed_intent_and_manual_verify(self):
        self.merge(consume=False, cargo="0.3.0")
        self.assertEqual(self.gate("portable")["publish"], "false")
        self.assertFalse(self.calls.exists())
        self.env["GITHUB_EVENT_NAME"] = "workflow_dispatch"
        self.event.write_text('{"inputs":{"publish":"false"}}')
        self.assertEqual(
            self.gate("npm"),
            {"selected": "ui astro-report", "publish": "false", "tag": ""},
        )
        self.event.write_text('{"inputs":{"publish":"true"}}')
        self.assertEqual(
            self.gate("portable"),
            {"selected": "portable", "publish": "true", "tag": ""},
        )

    def test_recover_failed_run_on_original_approved_sha(self):
        self.merge(cargo="0.3.0")
        (self.root / "workflow-fix").touch()
        self.commit("Repair workflow")
        self.env.update(GITHUB_SHA=self.git("rev-parse", "HEAD"), GITHUB_EVENT_NAME="workflow_dispatch")
        self.event.write_text(json.dumps({"inputs": {"publish": "true", "resume_run": "12"}}))
        run = dict(path=".github/workflows/publish-crates.yml", event="push", head_branch="main",
                   head_repository={"full_name": REPO}, status="completed", conclusion="failure", head_sha=self.sha)
        meta, jobs = self.work / "run", self.work / "jobs"
        self.env.update(SOURCE_RUN=str(meta), JOBS=str(jobs))
        meta.write_text(json.dumps(run))
        names = ["gate", "package", "image-rehearsal / image rehearsal"]
        jobs.write_text("".join(json.dumps(dict(name=n, conclusion="success")) + "\n" for n in names))
        self.assertEqual(self.gate("portable"), dict(selected="portable", publish="true", sha=self.sha, tag="v0.3.0"))
        self.event.write_text(json.dumps({"inputs": {"publish": "false", "resume_run": "12"}}))
        self.assertEqual(self.gate("portable"), dict(selected="portable", publish="false", sha=self.sha, tag=""))
        for key, value in [("event", "pull_request"), ("head_branch", "other"), ("path", "other"),
                           ("head_repository", {"full_name": "fork/seikika"}), ("head_sha", "main")]:
            with self.subTest(key=key):
                meta.write_text(json.dumps({**run, key: value}))
                self.assertEqual(self.gate("portable", False), {})
        meta.write_text(json.dumps(run))
        self.manifests(cargo="0.3.1")
        self.commit("Later Cargo release")
        self.assertEqual(self.gate("portable", False), {})
        self.git("reset", "--hard", "HEAD^")
        self.pr["head"]["ref"] = "unrelated-pr"
        self.pulls()
        self.assertEqual(self.gate("portable", False), {})
        self.pr["head"]["ref"] = BRANCH
        self.pulls()
        jobs.write_text("")
        self.assertEqual(self.gate("portable", False), {})

    def test_crate_plan_separates_first_uploads_and_verifies_every_archive(self):
        packages = ["seikika-cli", "seikika-existing", "seikika-new"]
        version = "0.3.0"
        archive_dir = self.work / "package"
        archive_dir.mkdir()
        metadata = self.work / "metadata"
        metadata.write_text(json.dumps(dict(target_directory=str(self.work), packages=[
            dict(name=name, version=version) for name in packages
        ])))
        hashes = {}
        for name in packages:
            data = name.encode()
            (archive_dir / f"{name}-{version}.crate").write_bytes(data)
            hashes[name] = hashlib.sha256(data).hexdigest()
        def record(name, ver=version, yanked=False):
            return json.dumps(dict(name=name, vers=ver, cksum=hashes[name], yanked=yanked)) + "\n200"
        def response(name, contents):
            (self.work / (name + ".response")).write_text(contents)
        response(packages[0], record(packages[0]))
        response(packages[1], record(packages[1], "0.2.1"))
        response(packages[2], "\n404")
        for name, script in [("cargo", 'cat "$METADATA"'), ("curl", 'for arg do :; done; cat "$FIXTURE/${arg##*/}.response"')]:
            program = self.work / name
            program.write_text("#!/bin/sh\n" + script + "\n")
            program.chmod(0o755)
        env = dict(self.env, METADATA=str(metadata), FIXTURE=str(self.work))
        entry = ["node", SCRIPTS / "release/crate-index.ts"]
        subprocess.run([*entry, "plan"], cwd=self.root, env=env, check=True)
        plan = dict(line.split("=", 1) for line in self.output.read_text().splitlines())
        self.assertEqual(plan["packages"], "--package seikika-existing")
        self.assertEqual(plan["first_uploads"], "seikika-new")
        env["RELEASE_ARCHIVES"] = plan["archives"]
        def verify():
            return subprocess.run([*entry, "verify"], env=env, capture_output=True).returncode
        self.assertNotEqual(verify(), 0)
        for name in packages:
            response(name, record(name))
        self.assertEqual(verify(), 0)
        response(packages[0], record(packages[0], yanked=True))
        self.assertNotEqual(verify(), 0)
        response(packages[0], record(packages[0]).replace(hashes[packages[0]], "0" * 64))
        self.assertNotEqual(verify(), 0)

    def test_preflight_uses_sdk_changeset_filenames(self):
        for name, expected in [
            ("agents.md", "true"),
            ("réglage.md", "true"),
            ("AGENTS.md", "false"),
            ("readme.md", "false"),
        ]:
            with self.subTest(name=name):
                self.manifests()
                path = self.root / ".changeset" / name
                path.write_text('---\n"seikika": patch\n---\n\nIntent\n')
                self.commit("Fixture base")
                base = self.git("rev-parse", "HEAD")
                path.unlink()
                self.manifests(cargo="0.3.0")
                self.commit("Version packages")
                self.event.write_text(json.dumps({"before": base}))
                output = subprocess.check_output(
                    ["node", SCRIPTS / "release/merged.ts", "portable-preflight"],
                    env=self.env,
                    cwd=self.root,
                    text=True,
                )
                self.assertEqual(output.strip(), expected)

    def test_downgrade(self):
        self.merge(ui="0.1.1")
        self.assertEqual(self.gate("npm", False), {})

    def test_dist_dispatch_and_recovery(self):
        self.merge(cargo="0.3.0")
        # Record remote operations. Even the first run creates no actual Git tag.
        self.env.update(
            REAL_GIT=shutil.which("git"), RELEASE_TAG="v0.3.0", REMOTE_TAG=""
        )
        wrapper = self.work / "git"
        wrapper.write_text("""#!/bin/sh
case "$1" in
  ls-remote) printf '%s' "$REMOTE_TAG" ;;
  push) echo "$*" >> "$CALLS" ;;
  *) exec "$REAL_GIT" "$@" ;;
esac
""")
        wrapper.chmod(0o755)

        def run(ok=True):
            self.calls.write_text("")
            result = subprocess.run(
                ["bash", SCRIPTS / "start-dist-release.sh"],
                env=self.env,
                cwd=self.root,
                capture_output=True,
                text=True,
            )
            self.assertEqual(result.returncode == 0, ok, result.stderr)
            return self.calls.read_text()

        calls = run()
        self.assertIn(f"push origin {self.sha}:refs/tags/v0.3.0", calls)
        self.assertIn("workflow run release.yml --ref v0.3.0", calls)
        self.env["REMOTE_TAG"] = f"{self.sha}\trefs/tags/v0.3.0"
        self.assertIn("workflow run", run())
        self.env["DIST_RUNS"] = json.dumps(
            [
                {
                    "event": "workflow_dispatch",
                    "headBranch": "v0.3.0",
                    "status": "completed",
                    "conclusion": "success",
                    "url": "release",
                }
            ]
        )
        calls = run()
        self.assertNotIn("push origin", calls)
        self.assertNotIn("workflow run", calls)
        self.env["DIST_RUNS"] = self.env["DIST_RUNS"].replace("success", "failure")
        self.assertNotIn("workflow run", run(False))
        self.env["REMOTE_TAG"] = "other\trefs/tags/v0.3.0"
        self.assertNotIn("workflow run", run(False))


if __name__ == "__main__":
    unittest.main(verbosity=2)
