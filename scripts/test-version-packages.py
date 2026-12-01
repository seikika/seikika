#!/usr/bin/env python3
"""Rehearse the workflow entry point against local Git and Cargo; simulate only gh."""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
BRANCH = "changeset-release/version-packages"


class CandidateOutputs(unittest.TestCase):
    @unittest.skipUnless(os.environ.get("GITHUB_HEAD_REF") == BRANCH, "runs on the rebuilt Version Packages PR")
    def test_reviewed_output_digests_match_the_rebuilt_candidate(self):
        subprocess.run(["node", SCRIPTS / "release/apply.ts", "--check-outputs"], cwd=SCRIPTS.parent, check=True)


class VersionWorkflow(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.work = Path(temp.name)
        self.remote = self.work / "origin.git"
        self.seed = self.work / "seed"
        self.seed.mkdir()
        shutil.copy(SCRIPTS.parent / "rust-toolchain.toml", self.seed)
        self.calls = self.work / "calls"
        gh = self.work / "gh"
        gh.write_text("""#!/bin/sh
echo "$*" >> "$CALLS"
case "$1 $2" in
  'auth setup-git') exit 0 ;;
  'api --method') if [ "$3" = PATCH ]; then cat "${6#body=@}" > "$BODY"; exit 0; fi
             [ "$MODE" != lookup-denied ] || exit 1
             if [ "$MODE" = exists ]; then echo 123; fi ;;
  'pr create') for arg do last=$arg; done; cat "$last" > "$BODY"
             [ "$MODE" != create-denied ] || { echo 'GitHub Actions is not permitted to create pull requests' >&2; exit 1; } ;;
  *) exit 2 ;;
esac
""")
        gh.chmod(0o755)
        self.env = {
            **os.environ,
            "PATH": str(self.work) + os.pathsep + os.environ["PATH"],
            "CALLS": str(self.calls),
            "BODY": str(self.work / "body"),
            "GITHUB_REPOSITORY_OWNER": "seikika",
            "CARGO_NET_OFFLINE": "true",
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": os.devnull,
        }
        self.git(self.work, "init", "--bare", "-b", "main", self.remote)
        self.git(self.seed, "init", "-b", "main")
        self.git(self.seed, "remote", "add", "origin", self.remote)
        scripts = self.seed / "scripts"
        scripts.mkdir()
        shutil.copy(SCRIPTS / "version-packages.sh", scripts)
        shutil.copytree(
            SCRIPTS / "release",
            scripts / "release",
            ignore=shutil.ignore_patterns("node_modules"),
        )
        (self.seed / ".gitignore").write_text("node_modules\n")
        (self.seed / "Cargo.toml").write_text(
            '[workspace]\nmembers=["lib"]\nresolver="2"\n[workspace.package]\nversion = "1.2.3"\n'
        )
        (self.seed / "lib/src").mkdir(parents=True)
        (self.seed / "lib/src/lib.rs").touch()
        (self.seed / "lib/Cargo.toml").write_text(
            '[package]\nname="demo"\nversion.workspace=true\nedition="2021"\n'
        )
        subprocess.run(
            ["cargo", "generate-lockfile"], cwd=self.seed, check=True, env=self.env
        )
        (self.seed / ".changeset").mkdir()
        (self.seed / ".changeset/config.json").write_text(
            json.dumps(
                {
                    "registry": {
                        "seikika": {"kind": "cargo-workspace", "path": "Cargo.toml"},
                        "@demo/ui": {"kind": "npm", "path": "ui/package.json"},
                    }
                }
            )
        )
        (self.seed / "ui").mkdir()
        (self.seed / "ui/package.json").write_text(
            '{"name":"@demo/ui","version":"4.0.0"}\n'
        )
        self.advance("No pending changesets")

    def git(self, cwd, *args):
        return subprocess.check_output(
            ["git", *args], cwd=cwd, text=True, env=self.env, stderr=subprocess.PIPE
        ).strip()

    def advance(self, title):
        self.git(self.seed, "add", "-A")
        self.git(
            self.seed,
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            title,
        )
        self.git(self.seed, "push", "origin", "HEAD:main")
        return self.git(self.seed, "rev-parse", "HEAD")

    def checkout(self, name):
        cwd = self.work / name
        self.git(self.work, "clone", "--no-local", self.remote, cwd)
        (cwd / "scripts/release/node_modules").symlink_to(
            SCRIPTS / "release/node_modules", target_is_directory=True
        )
        return cwd

    def workflow(self, checkout, mode="new", ok=True):
        result = subprocess.run(
            ["bash", "scripts/version-packages.sh"],
            cwd=checkout,
            env={**self.env, "MODE": mode},
            text=True,
            capture_output=True,
        )
        self.assertEqual(result.returncode == 0, ok, result.stdout + result.stderr)
        return result

    def test_generation_refresh_retry_and_no_changes(self):
        self.workflow(self.checkout("empty"))
        self.assertFalse(self.calls.exists())
        self.assertEqual(self.git(self.remote, "branch", "--list", BRANCH), "")
        (self.seed / ".changeset/mixed.md").write_text(
            '---\n"seikika": patch\n"@demo/ui": major\n---\n\nMixed change\n'
        )
        base = self.advance("First release")
        self.git(self.seed, "push", "origin", f"HEAD^:refs/heads/{BRANCH}")
        denied = self.workflow(self.checkout("denied"), "create-denied", ok=False)
        self.assertIn("authorized maintainer", denied.stderr)
        candidate = self.git(self.remote, "rev-parse", BRANCH)
        self.assertEqual(self.git(self.remote, "rev-parse", BRANCH + "^"), base)
        self.assertIn(
            'version = "1.2.4"', self.git(self.remote, "show", BRANCH + ":Cargo.lock")
        )
        self.assertEqual(
            json.loads(self.git(self.remote, "show", BRANCH + ":ui/package.json"))[
                "version"
            ],
            "5.0.0",
        )
        self.assertEqual(
            self.git(self.remote, "ls-tree", BRANCH, ".changeset/mixed.md"), ""
        )
        self.assertEqual(self.git(self.remote, "rev-parse", "main"), base)
        self.calls.write_text("")
        self.workflow(self.checkout("lookup"), "lookup-denied", ok=False)
        self.assertNotIn("pr create", self.calls.read_text())
        self.assertIn("already pushed", self.workflow(self.checkout("retry")).stdout)
        self.assertIn("pr create", self.calls.read_text())
        self.assertIn("version @demo/ui 4.0.0 -> 5.0.0", (self.work / "body").read_text())
        self.assertEqual(self.git(self.remote, "rev-parse", BRANCH), candidate)
        stale = self.checkout("stale")
        (self.seed / ".changeset/next.md").write_text(
            '---\n"seikika": minor\n---\n\nNext\n'
        )
        latest = self.advance("New main")
        self.assertIn("main advanced", self.workflow(stale, ok=False).stderr)
        self.assertEqual(self.git(self.remote, "rev-parse", BRANCH), candidate)
        self.calls.write_text("")
        self.workflow(self.checkout("fresh"), "exists")
        self.assertEqual(self.git(self.remote, "rev-parse", BRANCH + "^"), latest)
        self.assertIn(
            'version = "1.3.0"', self.git(self.remote, "show", BRANCH + ":Cargo.lock")
        )
        self.assertNotIn("pr create", self.calls.read_text())
        self.assertIn("api --method PATCH", self.calls.read_text())
        self.assertIn("version seikika 1.2.3 -> 1.3.0", (self.work / "body").read_text())

    def test_concurrent_branch_creation_rejects_lease(self):
        (self.seed / ".changeset/npm.md").write_text(
            '---\n"@demo/ui": patch\n---\n\nNpm only\n'
        )
        self.advance("Npm change")
        checkout = self.checkout("race")
        initial = self.git(self.seed, "rev-parse", "HEAD^")
        real_git = shutil.which("git")
        wrapper = self.work / "git"
        wrapper.write_text("""#!/bin/sh
if [ "$1" = ls-remote ]; then
  "$REAL_GIT" "$@" || exit 1
  exec "$REAL_GIT" --git-dir="$SCRATCH_ORIGIN" update-ref "$RACE_REF" "$RACE_SHA"
fi
exec "$REAL_GIT" "$@"
""")
        wrapper.chmod(0o755)
        self.env.update(
            REAL_GIT=real_git,
            SCRATCH_ORIGIN=str(self.remote),
            RACE_REF=f"refs/heads/{BRANCH}",
            RACE_SHA=initial,
        )
        self.workflow(checkout, ok=False)
        self.assertEqual(self.git(self.remote, "rev-parse", BRANCH), initial)
        self.assertNotIn("pr ", self.calls.read_text())

    def test_push_denial_does_not_attempt_pr(self):
        (self.seed / ".changeset/npm.md").write_text(
            '---\n"@demo/ui": patch\n---\n\nNpm only\n'
        )
        self.advance("Npm change")
        hook = self.remote / "hooks/pre-receive"
        hook.write_text("#!/bin/sh\nexit 1\n")
        hook.chmod(0o755)
        self.workflow(self.checkout("write-denied"), ok=False)
        self.assertNotIn("pr ", self.calls.read_text())
        self.assertEqual(self.git(self.remote, "branch", "--list", BRANCH), "")


if __name__ == "__main__":
    unittest.main(verbosity=2)
