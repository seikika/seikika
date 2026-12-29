#!/usr/bin/env python3
"""Parser tests for the Rust and Python line-coverage fittings."""

import contextlib
from hashlib import sha256
import io
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
import sys
from threading import Event
import time
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
from line_coverage import added_lines, coverage_records, new_uncovered, python_source, rust_sources


ROOT = "/repo"


class NewLinesTest(unittest.TestCase):
    def test_only_uncovered_lines_the_branch_added_are_listed(self):
        with tempfile.TemporaryDirectory() as tmp:
            git = ["git", "-C", tmp, "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]
            source = Path(tmp, "a.rs")
            subprocess.run([*git, "init", "-q", "-b", "main"], check=True)
            source.write_text("old 1\nold 2\n")
            subprocess.run([*git, "add", "."], check=True)
            subprocess.run([*git, "commit", "-qm", "base"], check=True)
            # Line 1 pushes both old lines down, so their numbers alone look new.
            source.write_text("new 1\nold 1\nold 2\n  new 2\n")
            added = added_lines("main", Path(tmp))
            self.assertEqual(added, {"a.rs": {1, 4}})
            self.assertEqual(new_uncovered(["a.rs:2-4", "b.rs:1"], added, Path(tmp)), ["a.rs:4: new 2"])


class LineCoverageTest(unittest.TestCase):
    def test_llvm_lcov_becomes_one_record_for_the_crate(self):
        lcov = "\n".join([
            "SF:/repo/crates/seikika-secrets/src/b64.rs",
            "DA:1,1",
            "DA:2,4",
            "end_of_record",
            "SF:/repo/crates/seikika-secrets/src/backends/file.rs",
            "DA:10,1",
            "DA:12,0",
            "DA:13,0",
            "DA:14,0",
            "DA:16,2",
            "end_of_record",
            "SF:/repo/target/debug/build/serde-abc/out/private.rs",
            "DA:1,0",
            "end_of_record",
            "SF:/usr/lib/rustlib/src/rust/library/core/src/lib.rs",
            "DA:1,1",
            "end_of_record",
        ])
        records = coverage_records(
            lcov,
            tool="llvm-cov",
            root=ROOT,
            keep=rust_sources("crates/seikika-secrets"),
            package={
                "name": "seikika-secrets",
                "path": "crates/seikika-secrets",
            },
        )
        self.assertEqual(records, [{
            "name": "seikika-secrets",
            "path": "crates/seikika-secrets",
            "tool": "llvm-cov",
            "linePercent": 57,
            "uncoveredLines": [
                "crates/seikika-secrets/src/backends/file.rs:12-14",
            ],
            "uncoveredLineCount": 3,
        }])

    def test_an_lcov_header_alone_cannot_certify_coverage(self):
        trace = ("SF:/repo/crates/example/src/lib.rs\nend_of_record\n"
                 "SF:/repo/crates/unrelated/src/lib.rs\nDA:1,1\nend_of_record\n")
        self.assertEqual(coverage_records(
            trace, tool="llvm-cov", root=ROOT, keep=rust_sources("crates/example"),
            package={"name": "example", "path": "crates/example"},
        ), [])

    def test_coverage_is_scoped_to_workspace_crates_and_local_sources(self):
        from rust_coverage import CRATES

        root = Path(__file__).resolve().parents[1]
        metadata = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--format-version=1", "--no-deps", "--locked"], cwd=root,
        ))
        members = {p["name"] for p in metadata["packages"] if p["id"] in metadata["workspace_members"]}
        self.assertFalse(set(CRATES) - members)
        self.assertIn("--no-default-features", CRATES["seikika-secrets"])

        keep = rust_sources("crates/seikika-model")
        self.assertTrue(keep("crates/seikika-model/src/manifest.rs"))
        # Its integration tests, a crate whose name extends it, and the crates
        # its tests load are counted elsewhere or not at all.
        self.assertFalse(keep("crates/seikika-model/tests/reference.rs"))
        self.assertFalse(keep("crates/seikika-model-extra/src/lib.rs"))
        self.assertFalse(keep("crates/seikika-expr/src/lib.rs"))
        self.assertFalse(keep("crates/seikika-model/src/schema.json"))

    def test_rust_job_objects_are_the_test_binaries_cargo_built(self):
        from rust_coverage import test_executables

        messages = "\n".join([
            json.dumps({"reason": "compiler-artifact", "profile": {"test": False},
                        "executable": None}),
            json.dumps({"reason": "compiler-artifact", "profile": {"test": True},
                        "executable": "/t/deps/seikika_model-1"}),
            json.dumps({"reason": "compiler-artifact", "profile": {"test": True},
                        "executable": "/t/deps/reference-2"}),
            json.dumps({"reason": "compiler-artifact", "profile": {"test": True},
                        "executable": "/t/deps/reference-2"}),
            json.dumps({"reason": "build-finished", "success": True}),
            "   Compiling seikika-model v0.1.0",
        ])
        self.assertEqual(
            test_executables(messages),
            ["/t/deps/seikika_model-1", "/t/deps/reference-2"],
        )

    def test_the_instrumented_build_shares_a_callers_target_dir(self):
        from rust_coverage import ROOT, coverage_target_dir

        # A shared CARGO_TARGET_DIR keeps one instrumented build for every
        # worktree (#499); without one it stays under this checkout.
        self.assertEqual(coverage_target_dir({"CARGO_TARGET_DIR": "/shared/target"}),
                         Path("/shared/target/coverage"))
        self.assertEqual(coverage_target_dir({}), ROOT / "target" / "coverage")
        self.assertEqual(coverage_target_dir({"CARGO_TARGET_DIR": ""}),
                         ROOT / "target" / "coverage")

    def test_overlapping_rust_suites_keep_roster_order_and_propagate_failure(self):
        import rust_coverage as coverage

        first, second, third = list(coverage.CRATES)[:3]
        finished = Event()
        calls = []

        def measure(name, args, env, tmp, dest):
            # Real measurements create this same private profile directory.
            (tmp / name).mkdir()
            calls.append(name)
            if name == first:
                self.assertTrue(finished.wait(timeout=5))
            if name == second:
                finished.set()
            return 17 if name == third else [{"name": name}]

        output = io.StringIO()
        with mock.patch.object(coverage, "measure", measure), contextlib.redirect_stdout(output):
            self.assertEqual(coverage.main([first, second, first, third]), 17)
        self.assertCountEqual(calls, [first, second, third])
        self.assertEqual([json.loads(line)["data"]["name"] for line in output.getvalue().splitlines()],
                         [first, second])

    def test_rust_records_are_reused_only_while_what_the_tests_read_is_unchanged(self):
        import rust_coverage as coverage

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / "checkout"
            for path in ("crates/a.rs", ".seikika/results.json", "docs/design/a.md", "docs/decisions/a.md",
                         "scripts/rust_coverage.py", "scripts/line_coverage.py", "scripts/other.py"):
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                (root / path).write_text("one\n")
            (root / ".gitignore").write_text("target/\n")
            for args in (["init", "-q"], ["add", "-A"]):
                subprocess.run(["git", *args], cwd=root, check=True)
            target = Path(directory) / "target"
            target.mkdir()
            measured, partial = [], []

            def measure(name, args, env, tmp, dest):
                measured.append(name)
                return [{"name": name} | ({} if partial else {"linePercent": 100})]

            def runs(*args, **env):
                measured.clear()
                clean = {k: v for k, v in os.environ.items() if k != "CI"}
                here = os.getcwd()
                output = io.StringIO()
                with (
                    mock.patch.object(coverage, "ROOT", root),
                    mock.patch.object(coverage, "measure", measure),
                    mock.patch.dict(os.environ, clean | {"CARGO_TARGET_DIR": str(target)} | env, clear=True),
                    contextlib.redirect_stdout(output), contextlib.redirect_stderr(io.StringIO()),
                ):
                    (target / "coverage").mkdir(exist_ok=True)
                    try:
                        self.assertEqual(coverage.main(list(args), keep=True), 0)
                    finally:
                        os.chdir(here)
                self.assertEqual([json.loads(line)["externalId"] for line in output.getvalue().splitlines()],
                                 [f"crate:{name}" for name in coverage.CRATES])
                return bool(measured)

            def index():
                return subprocess.check_output(["git", "status", "--porcelain"], cwd=root, text=True)

            self.assertTrue(runs())
            self.assertFalse(runs())
            for path in (".seikika/results.json", "docs/decisions/new.md", "scripts/other.py"):
                (root / path).write_text("two\n")
                self.assertFalse(runs(), path)
            for path in ("crates/a.rs", "docs/design/new.md", "new-directory/a", "scripts/line_coverage.py"):
                (root / path).parent.mkdir(exist_ok=True)
                (root / path).write_text("two\n")
                before = index()
                self.assertTrue(runs(), path)
                self.assertEqual(index(), before, "the caller's index changed")
                self.assertFalse(runs(), path)
            (root / "crates/a.rs").unlink()
            self.assertTrue(runs())
            self.assertTrue(runs("--fresh"))
            self.assertTrue(runs(CI="true"))
            for setting in ("RUSTFLAGS", "PROPTEST_CASES", "SEIKIKA_TIMINGS", "CARGO_PROFILE_DEV_OPT_LEVEL"):
                self.assertTrue(runs(**{setting: "1"}), setting)
            self.assertTrue(runs())
            marker = root / "target/rust-coverage-reused"
            marker.unlink()
            self.assertFalse(runs(SEIKIKA_CONNECTOR_CONFIG="{}"))
            self.assertTrue(marker.exists())
            marker.unlink()
            subprocess.run(["git", "update-index", "--split-index"], cwd=root, check=True)
            before = sorted(path.name for path in (root / ".git").iterdir())
            self.assertTrue(runs("--fresh"))
            self.assertFalse(marker.exists(), "a measurement said it was reused")
            self.assertEqual(sorted(path.name for path in (root / ".git").iterdir()), before)
            subprocess.run(["git", "update-index", "--assume-unchanged", "docs/design/a.md"], cwd=root, check=True)
            self.assertTrue(runs())
            self.assertTrue(runs(), "Git cannot see changes of a file with this mark")
            subprocess.run(["git", "update-index", "--no-assume-unchanged", "docs/design/a.md"], cwd=root, check=True)
            with mock.patch.object(Path, "replace", side_effect=OSError("disk full")):
                self.assertTrue(runs("--fresh"))
            (target / "coverage/records.json").write_text("{")
            self.assertTrue(runs())
            self.assertFalse(runs())
            partial.append(True)
            self.assertTrue(runs("--fresh"))
            self.assertTrue(runs(), "records without a result were used")

    def test_a_failed_or_overtaken_rust_run_is_not_kept(self):
        import rust_coverage as coverage

        with tempfile.TemporaryDirectory() as directory:
            env = {k: v for k, v in os.environ.items() if k != "CI"} | {"CARGO_TARGET_DIR": directory}
            kept = Path(directory) / "coverage/records.json"
            kept.parent.mkdir()
            here = os.getcwd()
            self.addCleanup(os.chdir, here)
            for measured, keys in ((7, ["a", "a"]), (None, ["a", "b"]), (None, [None, None])):
                with (
                    mock.patch.object(coverage, "measure",
                                      lambda name, *_: measured or [{"name": name}]),
                    mock.patch.object(coverage, "inputs", side_effect=keys),
                    mock.patch.dict(os.environ, env, clear=True),
                    contextlib.redirect_stdout(io.StringIO()),
                ):
                    self.assertEqual(coverage.main([], keep=True), measured or 0)
                self.assertFalse(kept.exists())
            with (mock.patch.object(coverage, "measure", lambda name, *_: [{"name": name, "linePercent": 1}]),
                  mock.patch.dict(os.environ, env, clear=True), contextlib.redirect_stdout(io.StringIO())):
                self.assertEqual(coverage.main([]), 0)
            self.assertFalse(kept.exists(), "only the command keeps records")

    def test_publish_once_stages_a_revision_bound_complete_roster(self):
        import self_evidence as publisher
        from rust_coverage import CRATES

        records = [{"type": "record", "kind": "crate-coverage", "externalId": f"crate:{n}",
                    "data": {"name": n}} for n in CRATES]
        with (
            tempfile.TemporaryDirectory() as directory,
            mock.patch.object(publisher, "revision", return_value="a" * 40),
            mock.patch.object(publisher, "collect", return_value=records) as collect,
            mock.patch.dict(os.environ, GITHUB_RUN_ID="42", GITHUB_RUN_ATTEMPT="2", GITHUB_JOB="self",
                            RUSTFLAGS="do-not-log", GITHUB_TOKEN="private-token"),
            mock.patch.object(subprocess, "check_output", return_value="tool 1.2.3 private-path"),
            contextlib.redirect_stderr(io.StringIO()) as diagnostics,
        ):
            dest = Path(directory) / "capture"
            publisher.publish(dest, rust_only=True)
            plan = json.loads((dest / "plan.json").read_bytes())
            self.assertEqual(plan["checkout"], "a" * 40)
            self.assertEqual(plan["format"], "internal-self-plan")
            self.assertNotIn("mode", plan)
            self.assertEqual(plan["portal"], "seikika")
            self.assertEqual(plan["root"], str(publisher.ROOT.resolve()))
            self.assertEqual(plan["job"], ["42", "2", "self"])
            [source] = plan["sources"]
            self.assertEqual(source["expected"]["crate-coverage"], [f"crate:{n}" for n in CRATES])
            [part] = source["parts"]
            self.assertEqual(part["path"], "rust-coverage.json")
            self.assertEqual(part["producer"], "seikika-self-portal")
            raw = (dest / part["path"]).read_bytes()
            self.assertEqual(part["sha256"], sha256(raw).hexdigest())
            receipt = json.loads(raw)
            self.assertEqual(receipt["format"], "internal-self-receipt")
            self.assertEqual(receipt["attempt"], part["attempt"])
            self.assertEqual(receipt["status"], "completed")
            self.assertEqual(receipt["task"], source["task"])
            self.assertEqual(receipt["subject"], plan["checkout"])
            self.assertEqual(receipt["records"], records)
            provenance = json.loads((dest / "provenance.json").read_bytes())["rust-coverage"]
            self.assertEqual(provenance["tools"], {"rustc": "1.2.3", "cargo": "1.2.3"})
            self.assertEqual(provenance["platform"]["os"], sys.platform)
            self.assertEqual(provenance["expected"], source["expected"])
            self.assertEqual(provenance["task"], source["task"])
            self.assertEqual(provenance["attempt"], part["attempt"])
            for secret in ("do-not-log", "private-token", "private-path"):
                self.assertNotIn(secret, diagnostics.getvalue())
                for path in dest.glob("*.json"):
                    self.assertNotIn(secret, path.read_text())
            collect.assert_called_once_with("rust-coverage", dest, mock.ANY)
            with self.assertRaises(FileExistsError):
                publisher.publish(dest, rust_only=True)
            again = Path(directory) / "new-attempt"
            publisher.publish(again, rust_only=True)
            self.assertEqual(collect.call_count, 2)
            [retry] = json.loads((again / "plan.json").read_bytes())["sources"]
            self.assertEqual(retry["task"], source["task"])
            self.assertNotEqual(retry["parts"][0]["attempt"], part["attempt"])
            self.assertNotEqual(retry["parts"][0]["sha256"], part["sha256"])

    def test_private_capture_flag_only_reaches_the_python_lint_child(self):
        import self_evidence as publisher

        key = "SEIKIKA_INTERNAL_SELF_CAPTURE"
        with mock.patch.dict(os.environ, {}, clear=True), mock.patch.object(
            subprocess, "check_output", return_value=b""
        ) as run:
            for name in ("maintainer-python", "maintainer-shell", "py-coverage", "js-coverage"):
                publisher.collect(name, Path("/capture"), Event())
                env = run.call_args.kwargs.get("env", os.environ)
                binaries = publisher.ROOT / "target/debug"
                self.assertEqual(env["SEIKIKA_CONNECTORS_DIR"], str(binaries))
                self.assertEqual(run.call_args.args[0][0], str(binaries / "seikika"))
                self.assertEqual(env.get(key), name if name == "maintainer-python" else None)
                self.assertNotIn(key, os.environ)

    def test_private_capture_retains_the_native_time_outside_actions(self):
        import self_evidence as publisher

        stamp = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(time.time() - 60))
        row = {"type": "record", "kind": "file", "externalId": "file:a", "data": {}, "observed_at": stamp}
        with (
            tempfile.TemporaryDirectory() as directory,
            mock.patch.dict(os.environ, {}, clear=True),
            mock.patch.object(publisher, "revision", return_value="a" * 40),
            mock.patch.object(publisher, "rosters", return_value={"maintainer-shell": {"file": ["file:a"]}}),
            mock.patch.object(publisher, "collect", return_value=[row]),
            mock.patch.object(publisher, "task_identity", return_value=("b" * 64, {})),
            contextlib.redirect_stderr(io.StringIO()),
        ):
            dest = Path(directory) / "capture"
            publisher.publish(dest)
            self.assertEqual(json.loads((dest / "plan.json").read_bytes())["job"], ["", "", ""])
            receipt = json.loads((dest / "maintainer-shell.json").read_bytes())
            self.assertEqual(receipt["records"], [row])
            self.assertLess(stamp, receipt["observedAt"])

    def test_private_capture_rejects_ambient_overrides_before_launch(self):
        import self_evidence as publisher

        for key in ("SEIKIKA_CONNECTOR_CONFIG_OVERRIDES", "SEIKIKA_INTERNAL_SELF_CAPTURE"):
            with (
                tempfile.TemporaryDirectory() as directory,
                mock.patch.dict(os.environ, {key: "secret"}),
                mock.patch.object(subprocess, "check_output") as run,
                self.assertRaisesRegex(ValueError, key),
            ):
                publisher.publish(Path(directory) / "inputs")
            run.assert_not_called()

    def test_publisher_rejects_redirected_git_checkout_before_measuring(self):
        import self_evidence as publisher

        for name in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR"):
            with self.subTest(variable=name), mock.patch.dict(os.environ, {name: "/other"}), \
                    mock.patch.object(subprocess, "check_output", return_value=b"") as git:
                with self.assertRaisesRegex(ValueError, name):
                    publisher.revision()
                git.assert_not_called()

    def test_rust_capture_uses_only_the_supported_portal_job(self):
        import self_evidence as publisher

        definition = (publisher.ROOT / ".seikika/standards/coverage.yaml").read_text()
        self.assertEqual(publisher.rust_command(), ["python3", "scripts/rust_coverage.py"])
        for changed in (
            definition.replace("scripts/rust_coverage.py", "different.py"),
            definition.replace("parse: ndjson", "parse: exit"),
            definition.replace("root: .", "root: other"),
        ):
            with (
                mock.patch.object(Path, "read_text", return_value=changed),
                mock.patch.object(subprocess, "Popen") as spawn,
                self.assertRaisesRegex(ValueError, "rust-coverage"),
            ):
                publisher.collect("rust-coverage", Path("/capture"), Event())
            spawn.assert_not_called()

    def test_rust_capture_forwards_lcov_destination_and_requires_success(self):
        import self_evidence as publisher

        program = "import json,sys; print(json.dumps({'args': sys.argv[2:]})); sys.exit(int(sys.argv[1]))"
        with tempfile.TemporaryDirectory() as directory:
            dest = Path(directory)
            with mock.patch.object(publisher, "rust_command", side_effect=[
                [sys.executable, "-c", program, code] for code in ["0", "7"]
            ]):
                rows = publisher.collect("rust-coverage", dest, Event())
                self.assertEqual(rows, [{"args": ["--lcov-dir", str(dest / "lcov")]}])
                with self.assertRaises(subprocess.CalledProcessError) as failure:
                    publisher.collect("rust-coverage", dest, Event())
                self.assertEqual(failure.exception.returncode, 7)

    def test_rust_capture_bounds_and_terminates_the_process_group(self):
        import self_evidence as publisher

        for limit in ("0", "-1", "4294967296", "bad"):
            with (
                mock.patch.dict(os.environ, SEIKIKA_REPORT_CONNECTOR_TIMEOUT_SECS=limit),
                mock.patch.object(subprocess, "Popen") as spawn,
                self.assertRaisesRegex(ValueError, "SEIKIKA_REPORT_CONNECTOR_TIMEOUT_SECS"),
            ):
                publisher.collect("rust-coverage", Path("/capture"), Event())
            spawn.assert_not_called()
        with (
            mock.patch.dict(os.environ, SEIKIKA_REPORT_CONNECTOR_TIMEOUT_SECS="7"),
            mock.patch.object(subprocess, "Popen") as spawn,
            mock.patch.object(os, "killpg", create=True) as terminate,
            mock.patch.object(publisher.time, "monotonic", side_effect=[10, 10, 17]),
        ):
            child = spawn.return_value.__enter__.return_value
            child.returncode = None
            child.communicate.side_effect = subprocess.TimeoutExpired("rust-coverage", 1)
            with self.assertRaisesRegex(ValueError, "timed out after 7s"):
                publisher.collect("rust-coverage", Path("/capture"), Event())
            self.assertTrue(spawn.call_args.kwargs["start_new_session"])
            terminate.assert_called_once_with(child.pid, mock.ANY)

    def test_failed_sibling_cancels_rust_capture_and_preserves_original_failure(self):
        import self_evidence as publisher

        started = Event()

        def collect(name, dest, stop):
            if name == "rust-coverage":
                started.set()
                self.assertTrue(stop.wait(timeout=5))
                raise RuntimeError("cancelled")
            self.assertTrue(started.wait(timeout=5))
            raise subprocess.CalledProcessError(4, "lint")

        with (
            tempfile.TemporaryDirectory() as directory,
            mock.patch.object(publisher, "revision", return_value="a"),
            mock.patch.object(publisher, "rosters", return_value={"rust-coverage": {}, "lint": {}}),
            mock.patch.object(publisher, "collect", side_effect=collect),
            mock.patch.object(publisher, "task_identity", return_value=("b" * 64, {})),
        ):
            dest = Path(directory) / "capture"
            with self.assertRaises(subprocess.CalledProcessError) as failure:
                publisher.publish(dest)
            self.assertEqual(failure.exception.returncode, 4)
            self.assertFalse((dest / "plan.json").exists())

    def test_failed_or_partial_measurement_never_commits_a_plan(self):
        import self_evidence as publisher

        row = {"type": "record", "kind": "metric", "externalId": "item:1", "data": {}}
        future = dict(row, observed_at="2099-01-01T00:00:00Z")
        stale = dict(row, observed_at="1970-01-01T00:00:00Z")
        for rows, revision in [([], "a"), ([row, row], "a"), ([row], "b"), ([future], "a"), ([stale], "a")]:
            with (
                tempfile.TemporaryDirectory() as directory,
                mock.patch.object(publisher, "revision", side_effect=["a", revision]),
                mock.patch.object(publisher, "rosters", return_value={"test": {"metric": ["item:1"]}}),
                mock.patch.object(publisher, "collect", return_value=rows),
                mock.patch.object(publisher, "task_identity", return_value=("b" * 64, {})),
                contextlib.redirect_stderr(io.StringIO()),
            ):
                dest = Path(directory) / "capture"
                with self.assertRaises(ValueError):
                    publisher.publish(dest)
                self.assertFalse((dest / "plan.json").exists())

    def test_published_rows_preserve_when_each_crate_was_measured(self):
        import rust_coverage as rust

        with (
            tempfile.TemporaryDirectory() as directory,
            mock.patch.object(rust, "measure", side_effect=lambda name, *_: [{"name": name}]),
            contextlib.redirect_stderr(io.StringIO()),
            contextlib.redirect_stdout(io.StringIO()) as snapshot,
        ):
            dest = Path(directory) / "lcov"
            self.assertEqual(rust.main(["--lcov-dir", str(dest)]), 0)
            records = [json.loads(line) for line in snapshot.getvalue().splitlines()]
            self.assertEqual([row["externalId"] for row in records], [f"crate:{n}" for n in rust.CRATES])
            with contextlib.redirect_stdout(io.StringIO()) as live:
                self.assertEqual(rust.main([]), 0)
            for row in records:
                self.assertRegex(row.pop("observed_at"), r"^\d{4}-.*T.*Z$")
            self.assertEqual(records, [json.loads(line) for line in live.getvalue().splitlines()])

    def test_failed_profile_merge_reports_space_on_both_filesystems(self):
        import rust_coverage

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            profiles = root / "seikika-model"
            target = root / "build" / "coverage"
            artifact = json.dumps({"reason": "compiler-artifact", "profile": {"test": True},
                                   "executable": str(target / "test-bin")})
            llvm_error = "invalid instrumentation profile data (file header is corrupt)\n"

            def run(argv, env=None):
                if "--no-run" in argv:
                    return subprocess.CompletedProcess(argv, 0, artifact, "")
                if argv[0] == "cargo":
                    (profiles / "truncated.profraw").write_bytes(b"short")
                    return subprocess.CompletedProcess(argv, 0, "", "")
                return subprocess.CompletedProcess(argv, 1, "", llvm_error)

            with (
                mock.patch.object(rust_coverage, "run", side_effect=run),
                mock.patch.object(rust_coverage, "llvm_tool", side_effect=Path),
                mock.patch.object(shutil, "disk_usage", side_effect=[
                    mock.Mock(free=46 * 1024**2), mock.Mock(free=900 * 1024**2),
                ]) as usage,
                contextlib.redirect_stderr(io.StringIO()) as stderr,
            ):
                result = rust_coverage.measure("seikika-model", ("--tests",),
                                               {"CARGO_TARGET_DIR": str(target)}, root)
            self.assertEqual(result, 1)
            self.assertIn(llvm_error, stderr.getvalue())
            self.assertIn(f"46 MiB free at {profiles}", stderr.getvalue())
            self.assertIn(f"900 MiB free at {target}", stderr.getvalue())
            self.assertIn("scripts/clean-target.py --dry-run", stderr.getvalue())
            self.assertEqual(usage.call_args_list, [mock.call(profiles), mock.call(target)])

    def test_missing_rust_sources_explain_a_shared_target_build(self):
        import rust_coverage

        root = Path("/current checkout")
        target = Path("/build cache/coverage")
        old = "/other checkout/crates/seikika-secrets/src/b64.rs"
        lcov = f"SF:/rustlib/core.rs\nSF:{old}\n"
        with (
            mock.patch.object(rust_coverage, "ROOT", root),
            contextlib.redirect_stderr(io.StringIO()) as stderr,
        ):
            rust_coverage.report_missing_sources("seikika-secrets", lcov, target)
        message = stderr.getvalue()
        self.assertIn(str(root / "crates/seikika-secrets/src"), message)
        self.assertIn(old, message)
        self.assertIn("cargo clean -p seikika-secrets --target-dir '/build cache/coverage'", message)

        with contextlib.redirect_stderr(io.StringIO()) as stderr:
            rust_coverage.report_missing_sources("seikika-secrets", "SF:/rustlib/core.rs\n", target)
        self.assertIn("/rustlib/core.rs", stderr.getvalue())
        self.assertNotIn("cargo clean", stderr.getvalue())

    def test_coverage_py_lcov_becomes_one_record_for_the_package(self):
        lcov = "\n".join([
            "SF:/repo/packages/infrastructure/collect.py",
            "DA:22,1",
            "DA:23,0",
            "end_of_record",
            "SF:/repo/packages/infrastructure/tests/test_collector.py",
            "DA:1,1",
            "end_of_record",
            "SF:scripts/not_measured.py",
            "DA:1,0",
            "end_of_record",
        ])
        records = coverage_records(
            lcov,
            tool="coverage",
            root=ROOT,
            keep=python_source,
            package={
                "name": "infrastructure",
                "path": "packages/infrastructure/seikika-package.yaml",
            },
        )
        self.assertEqual(records, [{
            "name": "infrastructure",
            "path": "packages/infrastructure/seikika-package.yaml",
            "tool": "coverage",
            "linePercent": 50,
            "uncoveredLines": ["packages/infrastructure/collect.py:23"],
            "uncoveredLineCount": 1,
        }])

    def test_python_job_calls_the_coverage_cli(self):
        from py_coverage import coverage_argv

        # pipx (pages CI) and pip install the console script. python -m coverage
        # only sees a module in that interpreter, so a pipx install reports
        # "No module named coverage".
        self.assertEqual(coverage_argv(), ["coverage"])


if __name__ == "__main__":
    unittest.main()
