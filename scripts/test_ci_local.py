#!/usr/bin/env python3
"""Tests for ci-local.py: expressions, conditions, step files and verdicts, and that it can read
every step of this repository's ci.yml.

    python3 scripts/test_ci_local.py      (mise run test:ci-local)
"""

import contextlib
import importlib.util
import io
import itertools
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import threading
import time
import unittest
from unittest import mock

import yaml

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("ci_local", ROOT / "scripts/ci-local.py")
ci = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ci)

CONTEXTS = {
    "github": {
        "event_name": "pull_request", "repository": "seikika/seikika", "head_ref": "topic",
        "event": {"pull_request": {"base": {"sha": "abc"}, "labels": [{"name": "x"}], "body": ""}},
    },
    "runner": {"temp": "/t"}, "env": {}, "needs": {}, "matrix": {},
    "steps": {"a": {"outputs": {"ok": "true"}, "outcome": "success"}},
}


def value(text, failed=False):
    return ci.Expression(text, CONTEXTS, failed).value()


class Expressions(unittest.TestCase):
    def test_operators_follow_githubs_precedence(self):
        self.assertTrue(value("github.event_name == 'pull_request' && steps.a.outputs.ok == 'true'"))
        self.assertTrue(value("steps.b.outputs.x == 'true' || github.head_ref != 'main'"))
        self.assertTrue(value("steps.a.outputs.ok == 'true' && (github.event_name == 'push' || steps.a.outcome == 'success')"))
        self.assertFalse(value("!cancelled() && steps.a.outcome != 'success'"))
        self.assertEqual(value("steps.none.outputs.x != '' && 'a' || 'b'"), "b")

    def test_a_missing_value_is_empty(self):
        self.assertEqual(ci.fill("[${{ steps.none.outputs.sha }}]", CONTEXTS), "[]")

    def test_functions(self):
        self.assertEqual(value("format('{0}/bin', runner.temp)"), "/t/bin")
        self.assertEqual(value("toJSON(github.event.pull_request.labels.*.name)"), '["x"]')
        self.assertTrue(value("failure()", failed=True))
        self.assertFalse(value("failure()"))

    def test_what_it_cannot_evaluate_is_never_true(self):
        for text in ("hashFiles('x')", "secrets.TOKEN", "github.event_name ==", "a ? b", "(github.ref"):
            with self.assertRaises(ci.Unsupported, msg=text):
                value(text)


class StepFiles(unittest.TestCase):
    def test_values_and_blocks(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "out"
            path.write_text("a=1=2\nb<<END\nline 1\nx=y\nEND\nc=\n")
            self.assertEqual(ci.outputs_of(path), {"a": "1=2", "b": "line 1\nx=y", "c": ""})

    def test_only_the_line_that_downloads_a_browser_is_replaced(self):
        script = 'npm ci\n"$T/.bin/playwright" install --with-deps chromium\nmise run storybook:probe\n'
        got = ci.PLAYWRIGHT_INSTALL.sub(":", script)
        self.assertEqual(got, "npm ci\n:\nmise run storybook:probe\n")

    def test_the_first_error_is_found_under_later_ones(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "log"
            log.write_text("ok 5 a wrong flag is a usage error\n[t] ERROR task failed\nOSError: [Errno 28] No space left on device\nx\ny\nFinished\ntask failed\n")
            first, last = ci.first_error(log)
        self.assertIn("No space left", first)
        self.assertEqual(last, ["y", "Finished", "task failed"])

    def test_a_ratchet_regression_is_the_first_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "log"
            log.write_text("· same    a\n✗ worse   ui · gradual-rust\n    clean: + clippy::redundant_closure\n"
                           "every scorecard: add -o md\nFinished in 74.96s\n")
            first, _ = ci.first_error(log)
        self.assertEqual(first, "✗ worse   ui · gradual-rust clean: + clippy::redundant_closure")


class Jobs(unittest.TestCase):
    """Whole jobs, run for real in a temporary checkout."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        home = Path(self.tmp.name)
        for name, path in {"HOME": home, "TREE": home / "tree", "STATE": home / "s.json",
                           "TOOLS": home / "tools"}.items():
            patch = mock.patch.object(ci, name, path)
            patch.start()
            self.addCleanup(patch.stop)
        (home / "tree/act").mkdir(parents=True)

    def run_job(self, steps, only=(), failed=False):
        plan = {"merge": "m", "base": "b", "head": "h", "branch": "topic", "steps": list(only), "failed": failed,
                "build": not failed, "ordinary": False}
        round_ = ci.Round(plan)
        job = ci.Job("j", {"steps": steps}, round_)
        job.run()
        return {r["step"]: r["verdict"] for r in round_.results}, round_

    def test_a_job_goes_on_after_a_failure_and_shares_env_path_and_outputs(self):
        got, _ = self.run_job([
            {"name": "set", "id": "s", "run": 'echo A=1 >> "$GITHUB_ENV"; echo o=2 >> "$GITHUB_OUTPUT"'},
            {"name": "bad", "run": "false"},
            {"name": "read", "run": 'test "$A" = 1 && test "${{ steps.s.outputs.o }}" = 2'},
            {"name": "after a failure", "if": "failure()", "run": "true"},
            {"name": "never", "if": "github.event_name == 'push'", "run": "false"},
        ])
        self.assertEqual(got, {"set": "passed", "bad": "failed", "read": "passed", "after a failure": "passed"})

    def test_an_unknown_action_is_not_run_rather_than_passed(self):
        got, _ = self.run_job([{"name": "x", "uses": "someone/else@v1"}])
        self.assertEqual(got, {"x": "not run"})

    def test_a_step_that_reads_an_artifact_back_is_not_run(self):
        got, _ = self.run_job([
            {"name": "keep", "id": "kept", "uses": "actions/upload-artifact@v1"},
            {"name": "read", "env": {"ID": "${{ steps.kept.outputs.artifact-id }}"}, "run": "false"},
            {"name": "next", "run": "true"},
        ])
        self.assertEqual(got, {"read": "not run", "next": "passed"})

    def test_a_full_disk_ends_the_round_with_one_reason(self):
        with mock.patch.object(ci.shutil, "disk_usage", return_value=mock.Mock(free=1e9)):
            got, round_ = self.run_job([{"name": "x", "run": "true"}, {"name": "y", "run": "true"}])
        self.assertEqual(got, {"free disk": "failed"})
        self.assertIn("1.0 GB left", round_.results[0]["note"])

    def test_only_a_job_that_passed_drops_its_files(self):
        for run, allowed, kept in (("true", False, False), ("false", True, False), ("false", False, True)):
            self.run_job([{"name": "x", "run": f'touch "$RUNNER_TEMP/big"; {run}', "continue-on-error": allowed}])
            self.assertEqual((ci.HOME / "jobs/j/temp/big").exists(), kept, (run, allowed))

    @unittest.skipUnless(Path("/proc/self/environ").exists(), "reads /proc")
    def test_what_escaped_its_step_is_stopped_later(self):
        self.run_job([{"name": "serve", "run": 'setsid sleep 300 & echo $! > "$GITHUB_WORKSPACE/pid"; sleep 0.3'}])
        other = subprocess.Popen(["sleep", "300"])
        self.addCleanup(other.wait)
        self.addCleanup(other.kill)
        pid = (ci.TREE / "pid").read_text().strip()
        self.assertEqual(ci.end_leftovers(), [pid])
        self.assertIsNone(other.poll())

    def test_an_old_build_is_deleted_only_when_a_round_then_fits(self):
        built = ci.TREE / "target/debug/libserde.rlib"
        for size, free, kept, needed in ((30e9, 20e9, True, 20), (5e9, 10e9, True, 20), (30e9, 10e9, False, 32)):
            built.parent.mkdir(parents=True, exist_ok=True)
            with built.open("w") as out:
                out.truncate(int(size))  # Sparse, so it takes no disk.
            with mock.patch.object(ci.shutil, "disk_usage", return_value=mock.Mock(free=free)), \
                    contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(ci.room()[1], needed)
            self.assertEqual(built.exists(), kept, (size, free))

    def test_old_programs_are_deleted_only_when_disk_is_short(self):
        deps = ci.TREE / "target/debug/deps"
        deps.mkdir(parents=True)
        for name in ("serve-0123456789abcdef", "libserde-0123456789abcdef.so"):
            (deps / name).touch(mode=0o755)
        for free, left in ((40e9, 2), (25e9, 1)):
            with mock.patch.object(ci.shutil, "disk_usage", return_value=mock.Mock(free=free)):
                ci.room()
            self.assertEqual(len(list(deps.iterdir())), left)

    def test_a_low_disk_is_cleaned_once_and_between_steps(self):
        script = ci.TREE / "scripts/clean-target.py"
        script.parent.mkdir(exist_ok=True)
        script.write_text("print('x', file=open('cleaned', 'a'))")
        _, round_ = self.run_job([])
        began, end = threading.Event(), threading.Event()

        def other_lane():
            with round_.step():
                began.set()
                end.wait(10)

        lane = threading.Thread(target=other_lane)
        lane.start()
        began.wait(10)
        with mock.patch.object(ci.shutil, "disk_usage", return_value=mock.Mock(free=5e9)):
            cleaner = threading.Thread(target=round_.make_room)
            cleaner.start()
            time.sleep(0.2)
            self.assertFalse((ci.TREE / "cleaned").exists())
            end.set()
            for thread in (lane, cleaner):
                thread.join(10)
            round_.make_room()
        self.assertEqual((ci.TREE / "cleaned").read_text(), "x\n")

    def test_wait_shows_each_result_once(self):
        _, round_ = self.run_job([{"name": "x", "run": "true"}])
        round_.plan |= {"began": 0, "left": {}, "failed": False}
        round_.save(done=True)
        args = mock.Mock(minutes=0)
        for expected in ("passed   0:00  j: x\n1 steps passed", "1 steps passed"):
            with contextlib.redirect_stdout(io.StringIO()) as out:
                self.assertEqual(ci.wait(args), 0)
            self.assertTrue(out.getvalue().startswith(expected), out.getvalue())

    def test_wait_names_the_failed_steps_in_each_call_of_a_running_round(self):
        _, round_ = self.run_job([{"name": "x", "run": "false"}])
        round_.plan |= {"began": 0, "left": {}, "failed": False}
        round_.save()
        with mock.patch.object(ci, "alive", return_value=True):
            for _ in range(2):
                with contextlib.redirect_stdout(io.StringIO()) as out:
                    self.assertEqual(ci.wait(mock.Mock(minutes=0)), 3)
                self.assertIn("failed so far  j: x (", out.getvalue())

    def test_a_chosen_step_says_which_jobs_lack_its_earlier_steps(self):
        steps = [{"name": "Get", "run": "x"}, {"uses": "a/b@v1"}, {"name": "Two", "run": "x"},
                 {"name": "Read", "run": "x"}, {"name": "Later", "run": "x"}]
        jobs = {"a": {"steps": steps}, "b": {"steps": [{"name": "Read", "run": "x"}]}}
        self.assertEqual(ci.left_out(jobs, ["read"]), {"a": 2})
        self.assertEqual(ci.left_out(jobs, ["get", "read"]), {"a": 1})

    def test_a_failure_the_workflow_allows_is_named(self):
        got, _ = self.run_job([
            {"name": "x", "id": "x", "continue-on-error": True, "run": "false"},
            {"name": "y", "run": 'test "${{ steps.x.outcome }}" = failure'},
        ])
        self.assertEqual(got, {"x": "failed as allowed", "y": "passed"})

    def test_a_local_action_gets_inputs_and_gives_outputs(self):
        (ci.TREE / "act/action.yml").write_text(yaml.safe_dump({
            "inputs": {"who": {"default": "nobody"}, "how": {"default": "well"}},
            "outputs": {"said": {"value": "${{ steps.say.outputs.said }}"}},
            "runs": {"using": "composite", "steps": [
                {"id": "say", "shell": "bash", "run": 'echo "said=${{ inputs.who }} ${{ inputs.how }}" >> "$GITHUB_OUTPUT"'},
            ]},
        }))
        got, _ = self.run_job([
            {"name": "act", "id": "a", "uses": "./act", "with": {"who": "Ada"}},
            {"name": "check", "run": 'test "${{ steps.a.outputs.said }}" = "Ada well"'},
        ])
        self.assertEqual(got["check"], "passed")

    def test_a_failure_inside_an_action_that_may_fail_is_allowed_too(self):
        (ci.TREE / "act/action.yml").write_text(yaml.safe_dump({
            "runs": {"using": "composite", "steps": [{"name": "gate", "shell": "bash", "run": "false"}]},
        }))
        got, _ = self.run_job([
            {"name": "act", "id": "a", "uses": "./act", "continue-on-error": True},
            {"name": "check", "run": 'test "${{ steps.a.outcome }}" = failure'},
        ])
        self.assertEqual(got, {"act / gate": "failed as allowed", "check": "passed"})

    def test_failed_steps_run_again_with_what_earlier_steps_set(self):
        steps = [
            {"name": "set", "run": 'mkdir "$RUNNER_TEMP/once"; echo A=1 >> "$GITHUB_ENV"'},
            {"name": "use", "run": 'test "$A" = 1 && test -d "$RUNNER_TEMP/once"'},
        ]
        steps.append({"name": "end", "run": 'test -e "$GITHUB_WORKSPACE/fixed"'})
        self.round({"j": steps})
        self.assertEqual(ci.saved("j")["gives"], ["set"])
        (ci.TREE / "fixed").touch()
        self.assertEqual(self.round({"j": steps}, "--failed"), ([("set", "passed"), ("end", "passed")], 0))

    def round(self, jobs, *options, stop_after=None):
        """A whole round as `start` plans it, in this process: its verdicts, and what `wait` returns."""
        texts = self.__dict__.setdefault("texts", {})
        text = yaml.safe_dump({"jobs": {name: {"steps": steps} for name, steps in jobs.items()}})
        texts[f"m{hash(text)}"] = text
        with contextlib.ExitStack() as stack, contextlib.redirect_stdout(io.StringIO()) as said:
            for name, value in {
                "git": lambda *args, **_: texts[args[1].split(":")[0]] if args[0] == "show" else "",
                "merge_commit": lambda *_: f"m{hash(text)}",
                "jobs_of": lambda read: yaml.safe_load(read(ci.WORKFLOW))["jobs"],
                "prepare": lambda _: None, "ordinary_can_read": lambda: False, "alive": lambda _: False,
                "selected": lambda jobs, only, *_: ({n: jobs[n] for n in only or jobs}, {}),
            }.items():
                stack.enter_context(mock.patch.object(ci, name, value))
            stack.enter_context(mock.patch.object(ci.subprocess, "Popen", return_value=mock.Mock(pid=0)))
            ci.main(["start", *options])
        plan = ci.read_state() | {"build": False}
        for key in ("pid", "results", "running", "done"):
            plan.pop(key)
        round_ = ci.Round(plan)
        if stop_after:
            record = round_.record

            def record_and_die(job, title, *rest):
                if title == stop_after:
                    raise KeyboardInterrupt
                record(job, title, *rest)
            round_.record = record_and_die
        try:
            for name in plan["jobs"]:
                ci.Job(name, {"steps": jobs[name]}, round_).run()
            round_.save(done=True)
        except KeyboardInterrupt:
            round_.save(done=True)
            ci.STATE.write_text(json.dumps(ci.read_state() | {"stopped": True}))
        with contextlib.redirect_stdout(said), mock.patch.object(ci, "moved", return_value=None):
            code = ci.wait(mock.Mock(minutes=0))
        return [(r["step"], r["verdict"]) for r in round_.results], code

    FIXTURE = [
        {"name": "make", "run": 'mkdir "$RUNNER_TEMP/repo"; echo 1 > "$RUNNER_TEMP/repo/n"; touch "$RUNNER_TEMP/own"'},
        {"name": "copy", "run": 'cd "$RUNNER_TEMP"; mv own moved; cp repo/n sum'},
        {"name": "other", "run": "true"},
        {"name": "read", "run": 'cd "$RUNNER_TEMP"; grep -qx 1 repo/n && test -e "$GITHUB_WORKSPACE/fixed"'},
        {"name": "change", "run": 'cd "$RUNNER_TEMP"; echo 2 > repo/n'},
        {"name": "last", "run": 'cd "$RUNNER_TEMP"; grep -qx 2 repo/n && test -e "$GITHUB_WORKSPACE/fixed"'},
    ]

    def test_a_file_that_later_steps_changed_is_made_again(self):
        got, code = self.round({"j": self.FIXTURE})
        self.assertEqual(([t for t, v in got if v == "failed"], code), (["read", "last"], 1))
        # Not fixed yet. The files are the first ones all the same, in each round.
        for _ in range(2):
            got, code = self.round({"j": self.FIXTURE}, "--failed")
            self.assertEqual(got, [("make", "passed"), ("copy", "passed"), ("read", "failed"),
                                   ("change", "passed"), ("last", "failed")])
        (ci.TREE / "fixed").touch()
        got, code = self.round({"j": self.FIXTURE}, "--failed")
        self.assertEqual((len(got), {v for _, v in got}, code), (5, {"passed"}, 0))

    def test_a_last_step_that_changed_nothing_runs_alone(self):
        steps = [*self.FIXTURE[:3], self.FIXTURE[3] | {"name": "end"}]
        self.round({"j": steps})
        (ci.TREE / "fixed").touch()
        self.assertEqual(self.round({"j": steps}, "--failed"), ([("end", "passed")], 0))

    def test_a_stopped_round_goes_on_with_all_that_did_not_run(self):
        (ci.TREE / "fixed").touch()
        jobs = {"a": [{"name": "alone", "run": "true"}, {"name": "skipped", "if": "false", "run": "false"}],
                "j": self.FIXTURE}
        got, code = self.round(jobs, stop_after="read")
        self.assertEqual((got[-1], code), (("other", "passed"), 1))
        self.assertEqual([ci.never_ran(ci.read_state(), {n: {"steps": s} for n, s in jobs.items()})],
                         [[["j", step["name"]] for step in self.FIXTURE]])
        self.assertEqual(ci.repeat("j", {"steps": self.FIXTURE}, ["last"]),
                         ([step["name"] for step in self.FIXTURE[:-1]], None))
        # The step was killed, so its job begins again. The other job had ended.
        got, code = self.round(jobs, "--failed", stop_after="make")
        self.assertEqual((got, code), ([], 1))
        half = ci.HOME / "jobs/j/temp/half"
        half.touch()
        got, code = self.round(jobs, "--failed")
        self.assertEqual((got, code), ([(step["name"], "passed") for step in self.FIXTURE], 0))
        self.assertFalse(half.exists())

    def test_a_round_that_filled_the_disk_goes_on_with_all_that_did_not_run(self):
        (ci.TREE / "fixed").touch()
        jobs = {"j": self.FIXTURE, "k": [{"name": "alone", "run": "true"}]}
        # Each step reads it twice.
        sizes = itertools.chain([mock.Mock(free=1e11)] * 6, itertools.repeat(mock.Mock(free=1e9)))
        with mock.patch.object(ci.shutil, "disk_usage", side_effect=lambda _: next(sizes)):
            got, code = self.round(jobs)
        self.assertEqual((got[-1], code), (("free disk", "failed"), 1))
        self.assertEqual([ci.saved(name)["done"] for name in jobs], [None, None])
        got, code = self.round(jobs, "--failed")
        self.assertEqual(([title for title, _ in got], {v for _, v in got}, code),
                         (["read", "change", "last", "alone"], {"passed"}, 0))

    def test_only_earlier_steps_that_gave_something_are_repeated(self):
        steps = [{"name": n, "run": f'echo {n}=1 >> "$GITHUB_ENV"; test {n} != use'} for n in ("set", "use", "late")]
        self.round({"j": steps})
        self.assertEqual(self.round({"j": steps}, "--failed")[0], [("set", "passed"), ("use", "failed")])

    def test_a_repeated_step_sees_nothing_of_later_steps(self):
        needs = {"env": 'test -n "$LATE"', "path": 'case "$PATH" in *late*) ;; *) exit 1; esac',
                 "file": 'test -e "$RUNNER_TEMP/late"', "output": 'test -n "${{ steps.late.outputs.x }}"'}
        steps = [{"name": "ok", "id": "ok", "run": "true"}]
        steps += [{"name": name, "run": run} for name, run in needs.items()]
        steps += [{"name": "outcome", "run": 'test "${{ steps.ok.outcome }}" = success && false'}]
        steps += [{"name": "late", "id": "late", "run": 'touch "$RUNNER_TEMP/late"; echo LATE=1 >> "$GITHUB_ENV"; '
                   'echo /late >> "$GITHUB_PATH"; echo x=1 >> "$GITHUB_OUTPUT"'}]
        steps += [{"name": "after", "run": needs["env"]}]
        first, _ = self.round({"j": steps})
        failed = [(name, "failed") for name in (*needs, "outcome")]
        self.assertEqual(first, [("ok", "passed"), *failed, ("late", "passed"), ("after", "passed")])
        for _ in range(2):
            self.assertEqual(self.round({"j": steps}, "--failed"), (failed, 1))
        # A step that did not run again still has its outcome.
        steps[-3]["run"] = 'test "${{ steps.ok.outcome }}" = success'
        self.assertIn(("outcome", "passed"), self.round({"j": steps}, "--failed")[0])

    def test_a_step_that_gives_something_finds_its_own_files_too(self):
        steps = [
            {"name": "make", "run": 'echo 1 > "$RUNNER_TEMP/n"'},
            {"name": "give", "run": 'grep -qx 1 "$RUNNER_TEMP/n"; echo A=1 >> "$GITHUB_ENV"'},
            {"name": "change", "run": 'echo 2 > "$RUNNER_TEMP/n"'},
            {"name": "build", "run": "true"},
            {"name": "use", "run": 'test "$A" = 2'},
        ]
        self.round({"j": steps})
        self.assertEqual(self.round({"j": steps}, "--failed")[0],
                         [("make", "passed"), ("give", "passed"), ("change", "passed"), ("use", "failed")])
        # Builds run again for a new commit, if a failed step comes after them.
        self.assertIn("build", ci.repeat("j", {"steps": steps}, ["use"], ["build"])[0])
        self.assertNotIn("build", ci.repeat("j", {"steps": steps}, ["give"], ["build"])[0])

    def test_a_job_that_an_older_script_ran_begins_again(self):
        self.round({"j": self.FIXTURE})
        path = ci.HOME / "jobs/j/saved.json"
        path.write_text(json.dumps({"env": {}, "path": [], "steps": {}, "gives": [], "made": {}}))
        self.assertEqual(len(self.round({"j": self.FIXTURE}, "--failed")[0]), len(self.FIXTURE))

    def test_only_a_changed_file_changes_the_mark_of_a_directory(self):
        with tempfile.TemporaryDirectory() as tmp:
            file = Path(tmp) / "d/f"
            file.parent.mkdir()
            file.write_text("1")
            (Path(tmp) / ci.STEP_FILES[0]).write_text("")
            before = ci.contents(tmp)
            self.assertEqual(list(before), ["d"])
            (file.parent / "t").mkdir()
            (file.parent / "t").rmdir()
            self.assertEqual(ci.contents(tmp), before)
            stat = file.stat()
            time.sleep(0.02)
            file.write_text("2")
            os.utime(file, ns=(stat.st_atime_ns, stat.st_mtime_ns))
            self.assertNotEqual(ci.contents(tmp), before)

    def test_stop_keeps_a_result_that_came_meanwhile(self):
        ci.STATE.write_text(json.dumps({"pid": 1, "results": [], "done": False}))

        def ps(*_, **__):
            ci.STATE.write_text(json.dumps({"pid": 1, "results": ["late"], "done": False}))
            return mock.Mock(stdout="")
        with mock.patch.object(ci, "alive", return_value=True), mock.patch.object(ci.os, "kill"), \
                mock.patch.object(ci.subprocess, "run", ps), contextlib.redirect_stdout(io.StringIO()):
            ci.stop(None)
        state = ci.read_state()
        self.assertEqual((state["results"], state["stopped"]), (["late"], True))

    def test_a_round_that_an_error_ended_did_not_pass(self):
        self.round({"j": [{"name": "x", "run": "true"}]})
        (ci.TREE / ci.WORKFLOW).parent.mkdir(parents=True)
        (ci.TREE / ci.WORKFLOW).write_text("jobs: {j: {steps: []}}")
        ci.STATE.write_text(json.dumps(ci.read_state() | {"done": False}))
        with mock.patch.object(ci.Round, "run", side_effect=OSError("chown")), self.assertRaises(OSError):
            ci.run_round(mock.Mock(lanes=1))
        self.assertFalse(ci.read_state()["done"])
        with mock.patch.object(ci, "alive", return_value=False), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(ci.wait(mock.Mock(minutes=0)), 1)

    def test_a_failed_step_with_a_new_name_is_not_forgotten(self):
        self.round({"a": [{"name": "x", "run": "false"}], "b": [{"name": "y", "run": "false"}]})
        got, _ = self.round({"a": [{"name": "z", "run": "false"}], "b": [{"name": "y", "run": "true"}]}, "--failed")
        self.assertEqual(got, [("z", "failed"), ("y", "passed")])

    def test_a_job_whose_steps_changed_begins_again(self):
        self.round({"j": [{"name": "x", "run": "false"}, {"name": "y", "run": "true"}]})
        steps = [{"name": "new", "run": "true"}, {"name": "x", "run": "true"}, {"name": "last", "run": "false"}]
        self.assertEqual(self.round({"j": steps}, "--failed"),
                         ([("new", "passed"), ("x", "passed"), ("last", "failed")], 1))

    def test_a_job_that_cannot_begin_is_a_failure(self):
        plan = {"merge": "m", "base": "b", "head": "h", "branch": "t", "steps": [], "failed": False,
                "build": False, "ordinary": False}
        round_ = ci.Round(plan)
        with mock.patch.object(ci, "Job", side_effect=[mock.Mock(failed=False), OSError("busy")]):
            round_.run({"j": {"steps": []}}, 1)
        self.assertEqual([(r["job"], r["verdict"]) for r in round_.results], [("j", "failed")])

    def test_a_new_commit_builds_again_what_a_failed_step_reads(self):
        jobs = {
            "ui": {"steps": [
                {"run": "mise run build:ui"}, {"name": "lint", "run": "mise run lint:js"},
                {"run": "mise run storybook:build"}, {"name": "probe", "run": "mise run storybook:probe"},
                {"run": "cargo build --locked"},
            ]},
            "other": {"steps": [{"run": "cargo build --locked"}, {"name": "probe", "run": "true"}]},
            "called": {"uses": "./.github/workflows/x.yml"},
        }
        self.assertEqual(
            ci.builds(jobs, [["ui", "probe"], ["ui", "gone"]]),
            [["ui", "mise run build:ui"], ["ui", "mise run storybook:build"]],
        )
        self.assertEqual(ci.builds(jobs, [["ui", "lint"]]), [["ui", "mise run build:ui"]])

    def test_a_new_container_gets_package_lists_before_a_package(self):
        done = mock.Mock(returncode=0)
        with mock.patch.object(ci.shutil, "which", lambda name: None if name == "zstd" else f"/bin/{name}"), \
                mock.patch.object(ci.os, "geteuid", lambda: 0), \
                mock.patch.object(ci.subprocess, "run", return_value=done) as run:
            ci.install_image_tools()
        self.assertEqual([call.args[0][1] for call in run.call_args_list], ["update", "install"])

    def test_packaged_crates_of_an_earlier_commit_are_compiled_again(self):
        debug, source = ci.HOME / "target/debug", ci.HOME / "cargo/registry/src"
        for name in ("deps", ".fingerprint/store-1a", ".fingerprint/serde-2b"):
            (debug / name).mkdir(parents=True)
        for name in ("-3c/store", "index.crates.io-4d/serde"):
            (source / name).mkdir(parents=True)
        (debug / "deps/store-1a.d").write_text(f"{debug}/deps/store-1a.d: {source}/-3c/store/src/lib.rs\n")
        (debug / "deps/serde-2b.d").write_text(f"x: {source}/index.crates.io-4d/serde/src/lib.rs\n")
        ci.forget_packaged(ci.HOME / "target", source, ["store"])
        self.assertEqual([p.name for p in (debug / ".fingerprint").iterdir()], ["serde-2b"])
        self.assertEqual([p.name for p in source.iterdir()], ["index.crates.io-4d"])

    def test_a_ruff_that_is_not_the_pinned_one_is_named(self):
        bin_ = ci.HOME / "ruff-bin"
        bin_.mkdir()
        self.assertIsNone(ci.other_ruff("0.14.0", str(bin_)))
        (bin_ / "ruff").write_text("#!/bin/sh\necho ruff 0.14.0\n")
        (bin_ / "ruff").chmod(0o755)
        self.assertIsNone(ci.other_ruff("0.14.0", str(bin_)))
        self.assertEqual(ci.other_ruff("0.15.1", str(bin_)), f"{bin_}/ruff is ruff 0.14.0")

    def test_packaged_crates_are_found_by_name_once_target_is_gone(self):
        source = ci.HOME / "by-name/registry/src"
        for name in ("-3c/store-0.19.0", "-5e/storefront-1.0.0", "index.crates.io-4d/store-0.18.0"):
            (source / name).mkdir(parents=True)
        ci.forget_packaged(ci.HOME / "by-name/target", source, ["store"])
        self.assertEqual(sorted(p.name for p in source.iterdir()), ["-5e", "index.crates.io-4d"])

    def test_a_test_that_did_not_run_as_an_ordinary_user_is_a_failure(self):
        said = mock.Mock(returncode=0, stdout="test result: ok. 0 passed; 0 failed")
        with mock.patch.object(ci.subprocess, "run", return_value=said), open(os.devnull, "w") as out:
            self.assertFalse(ci.passes_as_nobody("bin", "renamed", {}, out))
            said.stdout = "test result: ok. 1 passed; 0 failed"
            self.assertTrue(ci.passes_as_nobody("bin", "named", {}, out))
            self.assertFalse(ci.passes_as_nobody(None, "named", {}, out))


class ThisRepository(unittest.TestCase):
    """ci.yml may gain a construct that ci-local.py cannot read; this fails with that change."""

    def setUp(self):
        self.jobs = ci.jobs_of(lambda path: (ROOT / path).read_text())

    def test_every_action_is_prepared_or_local(self):
        for name, job in self.jobs.items():
            if name in ci.ELSEWHERE:
                continue
            for step in job["steps"]:
                uses = (step.get("uses") or "").split("@")[0]
                self.assertTrue(
                    not uses or uses in ci.PREPARED or uses.startswith("./"),
                    f"{name} uses {uses}: add it to PREPARED if it only sets up a runner",
                )

    def test_every_expression_can_be_evaluated(self):
        contexts = {k: {} for k in ("github", "runner", "steps", "needs", "env", "matrix", "inputs", "secrets")}
        for name, job in self.jobs.items():
            for step in job["steps"] if name not in ci.ELSEWHERE else []:
                ci.holds(step.get("if"), contexts, False)
                for text in re.findall(r"\$\{\{.*?\}\}", yaml.safe_dump(step), re.S):
                    ci.fill(text, contexts)

    def test_every_test_that_skips_for_root_is_run_as_an_ordinary_user(self):
        named = {test for tests in ci.ORDINARY.values() for test in tests}
        skipping = set()
        for path in (ROOT / "crates").rglob("*.rs"):
            for part in re.split(r"(?=\bfn \w+)", path.read_text())[1:]:
                if re.search(r"\bif .*\bis_root\(\)", part):
                    skipping.add(re.match(r"fn (\w+)", part)[1])
        self.assertEqual(skipping, named)

    def test_steps_left_to_github_still_exist(self):
        titles = {step_title for job in self.jobs.values() for step_title in
                  (ci.step_title(step, index) for index, step in enumerate(job.get("steps") or []))}
        self.assertLessEqual(ci.REMOTE_STEPS.keys(), titles)

    def test_jobs_that_cannot_run_here_still_exist(self):
        self.assertLessEqual(ci.ELSEWHERE.keys(), self.jobs.keys())


class Base(unittest.TestCase):
    """A round against a base that then gets another commit."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        home = Path(self.tmp.name)
        self.there, here = home / "there", home / "here"
        self.git(home, "init", "-q", "-b", "main", str(self.there))
        self.commit("one")
        self.git(home, "clone", "-q", str(self.there), str(here))
        (here / "scripts").mkdir()
        (here / "scripts/ci-changes.py").write_text("print('ui=true')\nprint('scale-gate=false')\n")
        self.git(here, "add", "-A")
        self.git(here, "commit", "-qm", "here")
        for name, path in {"ROOT": here, "HOME": home, "STATE": home / "round.json"}.items():
            patch = mock.patch.object(ci, name, path)
            patch.start()
            self.addCleanup(patch.stop)
        self.state = {
            "base_ref": "origin/main", "base": self.git(here, "rev-parse", "origin/main"),
            "head": self.git(here, "rev-parse", "HEAD"), "done": True, "failed": False,
            "results": [{"verdict": "passed"}],
        }

    def git(self, where, *args):
        user = ["-c", "user.name=t", "-c", "user.email=t@example.com"]
        return subprocess.run(["git", "-C", str(where), *user, *args], check=True, capture_output=True,
                              text=True).stdout.strip()

    def commit(self, name):
        (self.there / name).write_text(name)
        self.git(self.there, "add", "-A")
        self.git(self.there, "commit", "-qm", name)

    def ready(self):
        ci.STATE.write_text(ci.json.dumps(self.state))
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            status = ci.ready(None)
        return status, said.getvalue()

    def test_a_round_is_ready_until_the_base_moves(self):
        self.assertEqual(self.ready()[0], 0)
        self.commit("two")
        status, said = self.ready()
        self.assertEqual(status, 1)
        self.assertIn("1 new commit(s)", said)
        self.assertIn("and by ui", said)
        self.assertNotIn("scale-gate", said)

    def test_a_round_of_another_commit_or_with_a_failure_is_not_ready(self):
        self.state |= {"head": self.state["base"], "results": [{"verdict": "failed"}]}
        status, said = self.ready()
        self.assertEqual(status, 1)
        self.assertIn("1 step(s) failed", said)
        self.assertIn("not HEAD", said)


class Merge(unittest.TestCase):
    def test_a_conflict_with_the_base_stops_the_round(self):
        with tempfile.TemporaryDirectory() as tmp:
            def git(*args):
                command = ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", *args]
                return subprocess.run(command, cwd=tmp, check=True, capture_output=True, text=True).stdout.strip()

            def commit(text):
                (Path(tmp) / "f").write_text(text)
                git("add", "f")
                git("commit", "-qm", text)
                return git("rev-parse", "HEAD")

            git("init", "-q")
            start = commit("one")
            ours = commit("two")
            git("checkout", "-q", start)
            theirs = commit("three")
            plain = ci.git
            with mock.patch.object(ci, "git", lambda *a, **k: plain(*a, **{"cwd": tmp} | k)):
                with self.assertRaisesRegex(SystemExit, "conflicts with the base.*Conflicts: f"):
                    ci.merge_commit(ours, theirs)


class Environment(unittest.TestCase):
    def test_a_round_does_not_run_the_callers_build_output(self):
        path = "/work/seikika/target/debug:/usr/bin:/work/target/release:/home/me/target-tools/bin"
        with mock.patch.dict(os.environ, {"PATH": path}):
            found = ci.environment()["PATH"].split(":")
        self.assertEqual(found[-2:], ["/usr/bin", "/home/me/target-tools/bin"])
        self.assertEqual(found[:-2], [str(ci.TOOLS / "python/bin"), str(ci.TOOLS / "node/bin"), str(ci.TOOLS)])

    def test_env_prints_what_exec_sets_and_a_shell_can_read_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            tools = Path(tmp) / "it's here"
            tools.mkdir()
            (tools / ".exec").write_text(ci.fingerprint())
            out = io.StringIO()
            with mock.patch.object(ci, "TOOLS", tools), contextlib.redirect_stdout(out):
                self.assertEqual(ci.main(["env"]), 0)
            script = out.getvalue() + 'printf "%s|%s" "$SEIKIKA_OPENFGA_BIN" "$PATH"'
            openfga, path = subprocess.run(
                ["bash", "-c", script], capture_output=True, text=True, check=True).stdout.split("|")
        self.assertEqual(openfga, str(tools / "openfga"))
        self.assertIn(str(tools), path.split(":"))
        self.assertNotIn("export HOME=", script)


if __name__ == "__main__":
    unittest.main()
