#!/usr/bin/env python3
"""Run the jobs a pull request gets on GitHub on this machine, before a push spends a CI run.

    python3 scripts/ci-local.py start              # test HEAD merged into origin/main, in the background
    python3 scripts/ci-local.py wait               # until it ends, or 9 minutes; run it again then
    python3 scripts/ci-local.py start --failed     # run again only the steps that did not pass
    python3 scripts/ci-local.py ready              # just before the push: is that still the newest base?
    python3 scripts/ci-local.py exec -- COMMAND    # one command in this checkout, with CI's tools

`start` reads the steps from ci.yml and from pages.yml's `build` job, here called `pages`, so there
is no second list to keep. It makes the merge commit
a pull request would be tested at (a conflict with the base stops it at once), checks that out in a
directory of its own and runs there: you can go on editing, and a file you forgot to commit is
missing there as it would be in CI. Jobs behind `changes` run only when ci-changes.py selects them.

A job goes on after a failed step, so one round shows every fault; the first is the one to read.
Steps that need GitHub itself are listed as "not run", with the reason. They are never a pass.

    start  [--base REF] [--job NAME]... [--step TEXT]... [--all] [--failed] [--lanes N]
    wait   [--minutes N]    exit 0 every step passed, 1 a step failed, 2 no round, 3 still running
    ready                   exit 0 when the last round passed on this commit and the base has not moved
    stop                    end the round that is running
    list   [--base REF]     the jobs and steps `start` would run
    exec   -- COMMAND       puts mise, OpenFGA, Vale, ruff and the other pinned tools on PATH and sets
                            what CI sets, so a shell needs no exports. Tests that need OpenFGA fail
                            without it instead of being skipped
    env                     prints what `exec` sets as `export` lines, for a file to source

The checkout, logs and tools stay in $SEIKIKA_CI_LOCAL (default
~/.cache/seikika-ci-local, or /var/tmp/seikika-ci-local for root).
docs/design/maintainer-sdlc.md §4 says what a local round does and does not show.
"""

import argparse
import contextlib
import hashlib
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import signal
from stat import S_ISDIR
import subprocess
import sys
import tempfile
import threading
import time

import yaml

ROOT = Path(__file__).resolve().parents[1]
# Root's home is closed to the postgres user, which the acceptance scripts run PostgreSQL as.
CACHE = Path("/var/tmp") if os.geteuid() == 0 else Path.home() / ".cache"
HOME = Path(os.environ.get("SEIKIKA_CI_LOCAL") or CACHE / "seikika-ci-local")
TREE, TOOLS, STATE = HOME / "checkout", HOME / "tools", HOME / "round.json"
WORKFLOW = ".github/workflows/ci.yml"
# This workflow's job `build` runs on every pull request too. Here it is the job `pages`.
PAGES = ".github/workflows/pages.yml"
SLUG = "seikika/seikika"
CHROMIUM = Path("/opt/pw-browsers/chromium")
# The Node that actions/setup-node gives CI, for a machine whose own is another major version.
NODE = "24.24.0"
NODE_SHA256 = "dde10a3a9dc4b3a942ecd0aef322dd9ed3ad869eebe7988cfba8101efd6ea937"
STEP_MINUTES = 45
# A round that runs out of disk fails with "linking with cc failed" or a Python traceback.
FREE_GB = 32
# What a round adds to the build that an earlier one left.
FREE_GB_AGAIN = 20
# Below this, a round removes once what its own builds have replaced.
LOW_GB = 8
STOP_GB = 2

# Jobs whose subject is GitHub or another machine, so a run here would show nothing.
ELSEWHERE = {
    "changes": "selects the jobs; `start` does that itself",
    "embedded-ui-portability": "needs Windows and macOS",
    "npm-candidate": "applies to the release pull request",
    "observation-shadow": "compares two GitHub workflow runs",
    "merge-readiness": "sums up the jobs on GitHub",
    "inspect-capacity": "inspects GitHub's runners",
}
# Jobs and steps that start containers.
DOCKER_JOBS = {"gitlab-acceptance"}
DOCKER_STEP = re.compile(r"mise run (?:acceptance:service-catalog|test:package-registries)\b")
NO_DOCKER = "needs a Docker daemon; start one with `dockerd` and add --job to run it"
# Actions that prepare a runner. This script prepares the machine instead (`prepare`).
PREPARED = {
    "actions/checkout", "actions/setup-node", "actions/setup-python", "actions/setup-go",
    "Swatinem/rust-cache", "jdx/mise-action", "actions/cache", "./.github/actions/mise-tasks",
    "actions/upload-artifact", "actions/upload-pages-artifact",
}
UPLOAD = "actions/upload-artifact"
# Steps that need more of GitHub than one checkout does, by their title.
REMOTE_STEPS = {
    "Public organization federation snapshot": "scans every public repository of the organization",
    # Without this program `check:release-build` still builds, measures sizes and tests.
    "Check the published 0.22 comparison binary":
        "its time limits fit GitHub's runners, and half of the tries on an idle session fail them (#1096)",
}
# What GitHub's runner image has and a cloud session's may not: the command and its Debian package.
IMAGE_TOOLS = {"zstd": "zstd"}
# A step's variable that this machine cannot honour, and what the round then leaves unshown.
UNPRIVILEGED = "SEIKIKA_REQUIRE_LANDLOCK"
# Tests that return early for root, by the test binary they are in. A round that runs as root runs
# them once more as another user, because their early pass shows nothing.
ORDINARY = {
    "seikika_api": ["a_confined_connector_cannot_read_a_sibling"],
    "serve": ["a_same_user_process_cannot_read_the_server_environment"],
}
ORDINARY_STEP = "Tests that show nothing when root runs them, as an ordinary user"
# Where Cargo unpacks the crates of a registry that has no host, as the packaged ones do.
PACKAGED = re.compile(r"/\S+/registry/src/-[0-9a-f]+(?=/)")
# What the runner gives each step to write to, in RUNNER_TEMP.
STEP_FILES = ("github-env", "github-path", "github-output", "github-step_summary")
# A step that only builds what later steps of its job read.
BUILD = re.compile(r"^(cargo build|mise run (\w+:)?build)\b[^\n]*$")
# `playwright install` downloads a browser from a host that cloud sessions block.
PLAYWRIGHT_INSTALL = re.compile(r"""^.*playwright["']?\s+install\b.*$""", re.M)


# --- Expressions -------------------------------------------------------------------------------

TOKEN = re.compile(
    r"\s*(?:(?P<str>'(?:[^']|'')*')|(?P<num>\d+(?:\.\d+)?)|(?P<op>&&|\|\||==|!=|!|\(|\)|,)"
    r"|(?P<name>[A-Za-z_][\w.*-]*))"
)


class Unsupported(Exception):
    """An expression this script cannot evaluate. The step is then "not run", never a pass."""


class Expression:
    """The subset of GitHub's expression language that ci.yml and the local actions use."""

    def __init__(self, text, contexts, failed):
        self.contexts, self.failed, self.tokens, at = contexts, failed, [], 0
        text = text.strip()
        while at < len(text):
            m = TOKEN.match(text, at)
            if not m:
                raise Unsupported(f"cannot read the expression {text!r}")
            self.tokens.append((m.lastgroup, m[m.lastgroup]))
            at = m.end()

    def value(self):
        result = self.either()
        if self.tokens:
            raise Unsupported(f"unexpected {self.tokens[0][1]!r} in an expression")
        return result

    def take(self, *operators):
        if self.tokens and self.tokens[0][0] == "op" and self.tokens[0][1] in operators:
            return self.tokens.pop(0)[1]
        return None

    def either(self):
        left = self.both()
        while self.take("||"):
            right = self.both()
            left = left or right
        return left

    def both(self):
        left = self.compare()
        while self.take("&&"):
            right = self.compare()
            left = right if left else left
        return left

    def compare(self):
        left = self.unary()
        while operator := self.take("==", "!="):
            same = text_of(left).lower() == text_of(self.unary()).lower()
            left = same if operator == "==" else not same
        return left

    def unary(self):
        if self.take("!"):
            return not self.unary()
        if self.take("("):
            inner = self.either()
            if not self.take(")"):
                raise Unsupported("an unclosed parenthesis in an expression")
            return inner
        if not self.tokens:
            raise Unsupported("an expression that ends early")
        kind, token = self.tokens.pop(0)
        if kind == "str":
            return token[1:-1].replace("''", "'")
        if kind == "num":
            return float(token) if "." in token else int(token)
        if kind != "name":
            raise Unsupported(f"unexpected {token!r} in an expression")
        if self.take("("):
            arguments = []
            while not self.take(")"):
                arguments.append(self.either())
                self.take(",")
                if not self.tokens:
                    raise Unsupported("an unclosed call in an expression")
            return self.call(token, arguments)
        return self.lookup(token)

    def call(self, name, arguments):
        if name in ("always", "success", "failure", "cancelled"):
            return {"always": True, "cancelled": False}.get(name, self.failed == (name == "failure"))
        if name == "contains" and len(arguments) == 2:
            return text_of(arguments[1]).lower() in text_of(arguments[0]).lower()
        if name == "format":
            return re.sub(r"\{(\d+)\}", lambda m: text_of(arguments[int(m[1]) + 1]), arguments[0])
        if name == "toJSON" and len(arguments) == 1:
            return json.dumps(arguments[0])
        raise Unsupported(f"the function {name}() in an expression")

    def lookup(self, path):
        if path in ("true", "false", "null"):
            return {"true": True, "false": False, "null": None}[path]
        head, *rest = path.split(".")
        if head not in self.contexts:
            raise Unsupported(f"the context {head!r} in an expression")
        value = self.contexts[head]
        for i, key in enumerate(rest):
            if key == "*":
                return [item.get(rest[i + 1]) for item in value or []]
            value = value.get(key) if isinstance(value, dict) else None
        return value


def text_of(value):
    if value is None:
        return ""
    if isinstance(value, bool):
        return "true" if value else "false"
    return str(value)


def fill(text, contexts, failed=False):
    """Replace every ${{ … }} in a value of the workflow."""
    return re.sub(
        r"\$\{\{(.*?)\}\}",
        lambda m: text_of(Expression(m[1], contexts, failed).value()),
        text_of(text),
        flags=re.S,
    )


def holds(condition, contexts, failed):
    """Whether a step's `if` is true. As on GitHub, one that names no status needs success. A local
    round goes on after a failure, so that implied success() is not required here."""
    if condition is None:
        return True
    text = str(condition).strip()
    if text.startswith("${{") and text.endswith("}}"):
        text = text[3:-2]
    return bool(Expression(text, contexts, failed).value())


# --- One job -----------------------------------------------------------------------------------


def outputs_of(path):
    """Read a GITHUB_ENV or GITHUB_OUTPUT file: NAME=value lines and NAME<<END blocks."""
    found, lines = {}, iter(path.read_text().splitlines() if path.exists() else [])
    for line in lines:
        if m := re.match(r"([^=<\s]+)<<(.+)$", line):
            block = []
            for inner in lines:
                if inner == m[2]:
                    break
                block.append(inner)
            found[m[1]] = "\n".join(block)
        elif "=" in line:
            name, _, value = line.partition("=")
            found[name] = value
    return found


class Job:
    def __init__(self, name, spec, round_):
        self.name, self.spec, self.round = name, spec, round_
        self.dir = HOME / "jobs" / name
        self.temp = self.dir / "temp"
        kept = saved(name) if round_.failed_only else {}
        # `repeat` chose every step that gives these something, so nothing of a later step is here.
        self.env, self.path, self.steps = {}, [], {}
        self.before = kept.get("steps", {})
        # Steps that gave later ones an environment, a PATH or outputs.
        self.gives = set(kept.get("gives", []))
        # What each step changed in RUNNER_TEMP.
        self.touched = kept.get("touched", {})
        for left in round_.plan.get("gone", {}).get(name, []):
            remove(self.temp / left)
        self.failed = self.cut = False
        self.temp.mkdir(parents=True, exist_ok=True)
        if os.geteuid() == 0:
            self.temp.chmod(0o1777)

    def contexts(self, **more):
        base = {
            "github": self.round.github,
            "runner": {"temp": str(self.temp), "os": "Linux", "arch": "X64"},
            "steps": self.steps, "needs": {}, "env": self.env, "matrix": {}, "inputs": {},
            "secrets": {"GITHUB_TOKEN": self.round.github["token"]},
        }
        return base | more

    def run(self):
        passed = False
        try:
            passed = self.run_steps(self.spec["steps"], self.contexts(), self.spec.get("env") or {}, "")
        except Exception as error:  # A fault of this script must show as a failed step.
            self.round.record(self.name, "ci-local itself", "failed", 0, None, repr(error))
        # With a full disk even this can fail, and a job without it begins again.
        self.save(done=None if self.cut else self.round.plan.get("began"))
        if passed:
            # Gigabytes that only this job reads, and `--failed` does not repeat it.
            shutil.rmtree(self.temp, ignore_errors=True)

    def save(self, running=None, done=None):
        """Keep what `start --failed` needs, also when the round is killed in the step `running`."""
        kept = {"env": self.env, "path": self.path, "steps": self.steps, "gives": sorted(self.gives),
                "touched": self.touched, "running": running, "done": done}
        part = self.dir / "saved.part"
        part.write_text(json.dumps(kept))
        part.replace(self.dir / "saved.json")

    def run_steps(self, steps, contexts, env, prefix, action=None, allowed=False):
        """Run steps in order. `action` is the directory of the local action they belong to, and
        `allowed` says that the step which uses it may fail."""
        defaults = ((self.spec.get("defaults") or {}).get("run") or {}) if action is None else {}
        failed, unsent = False, set()
        for index, step in enumerate(steps):
            title = prefix + step_title(step, index)
            uses = (step.get("uses") or "").split("@")[0]
            if self.round.disk_full():
                self.cut = True
                return False
            if uses in PREPARED:
                if uses == UPLOAD and step.get("id"):
                    unsent.add(step["id"])
                continue
            if action is None and not self.round.wants(self.name, title):
                if step.get("id") in self.before:
                    self.steps[step["id"]] = self.before[step["id"]]
                continue
            started, log = time.monotonic(), self.dir / f"{len(self.round.results):03d}.log"
            state = {"outputs": {}, "outcome": "skipped"}
            try:
                scope = contexts | {"env": self.env | env}
                if not holds(step.get("if"), scope, failed):
                    ok = None
                elif title in REMOTE_STEPS:
                    raise Unsupported(REMOTE_STEPS[title])
                elif uses.startswith("./"):
                    self.round.now(self.name, title)
                    ok, state["outputs"] = self.run_action(uses, step, scope, title)
                elif uses:
                    raise Unsupported(f"the action {uses}")
                elif reads_outputs(step, unsent):
                    raise Unsupported("reads back an artifact, which only GitHub stores")
                elif DOCKER_STEP.search(step["run"]) and not docker():
                    raise Unsupported(NO_DOCKER)
                else:
                    self.round.now(self.name, title)
                    where = step.get("working-directory") or defaults.get("working-directory")
                    self.save(running=outer(title))
                    before = contents(self.temp)
                    with self.round.step():
                        ok, state["outputs"] = self.run_script(step, scope, env, where, log, action)
                    after = contents(self.temp)
                    changed = {f for f in before.keys() | after.keys() if before.get(f) != after.get(f)}
                    self.touched[outer(title)] = sorted(changed.union(self.touched.get(outer(title), [])))
                    if state["outputs"] or self.gave:
                        self.gives.add(outer(title))
            except Unsupported as reason:
                self.round.record(self.name, title, "not run", 0, None, str(reason))
                ok = None
            else:
                if ok is not None and not uses:
                    verdict = "passed" if ok else "failed"
                    if not ok and (allowed or step.get("continue-on-error")):
                        verdict = "failed as allowed"
                    seconds = time.monotonic() - started
                    self.round.record(self.name, title, verdict, seconds, log, None)
            if ok is not None:
                state["outcome"] = "success" if ok else "failure"
            if step.get("id"):
                contexts["steps"][step["id"]] = state
            if ok is False and not step.get("continue-on-error"):
                failed = True
        self.failed = self.failed or failed
        return not failed

    def run_action(self, uses, step, contexts, title):
        """Run a composite action of this repository."""
        if uses in self.round.once:
            return self.round.build_once(self, uses, title), {}
        directory = TREE / uses
        spec = yaml.safe_load((directory / "action.yml").read_text())
        given = {k: fill(v, contexts) for k, v in (step.get("with") or {}).items()}
        defaults = {k: text_of(v.get("default")) for k, v in (spec.get("inputs") or {}).items()}
        inner = self.contexts(inputs=defaults | given, steps={})
        env = {k: fill(v, contexts) for k, v in (step.get("env") or {}).items()}
        allowed = bool(step.get("continue-on-error"))
        ok = self.run_steps(spec["runs"]["steps"], inner, env, f"{title} / ", directory, allowed)
        outputs = {k: fill(v["value"], inner) for k, v in (spec.get("outputs") or {}).items()}
        return ok, outputs

    def run_script(self, step, contexts, env, where, log, action):
        files = {name.removeprefix("github-").upper(): self.temp / name for name in STEP_FILES}
        for path in files.values():
            path.write_text("")
        script = fill(step["run"], contexts)
        if CHROMIUM.exists():
            script = PLAYWRIGHT_INSTALL.sub(": # the browser is already here", script)
        full = self.round.env | self.env
        # `environment` sets one Cargo profile for all jobs. A job's own would build the shared
        # target/ again and hold Cargo's lock meanwhile.
        full |= {k: fill(v, contexts) for k, v in env.items() if not k.startswith("CARGO_PROFILE_")}
        full |= {k: fill(v, contexts) for k, v in (step.get("env") or {}).items()}
        if os.geteuid() == 0:
            full.pop(UNPRIVILEGED, None)
        full |= {f"GITHUB_{n}": str(p) for n, p in files.items()}
        full |= {"RUNNER_TEMP": str(self.temp), "PATH": ":".join([*self.path, full["PATH"]])}
        if action is not None:
            full["GITHUB_ACTION_PATH"] = str(action)
        strict = ["-o", "pipefail"] if step.get("shell") == "bash" else []
        cwd = TREE / fill(where or ".", contexts)
        with log.open("w") as out:
            process = subprocess.Popen(
                ["bash", "--noprofile", "--norc", "-e", *strict, "-c", script],
                cwd=cwd, env=full, stdin=subprocess.DEVNULL, stdout=out, stderr=out,
                start_new_session=True,
            )
            try:
                ok = process.wait(STEP_MINUTES * 60) == 0
            except subprocess.TimeoutExpired:
                out.write(f"\nci-local: stopped after {STEP_MINUTES} minutes\n")
                ok = False
            finally:
                # A server the step left behind would hold its port in the next step.
                end_group(process.pid)
        self.gave = any(files[name].stat().st_size for name in ("ENV", "PATH"))
        self.env |= outputs_of(files["ENV"])
        self.path[:0] = [p for p in files["PATH"].read_text().split("\n") if p]
        return ok, outputs_of(files["OUTPUT"])


def ordinary_can_read():
    """Whether another user can run this checkout's test binaries. Root's home is closed to them."""
    return bool(shutil.which("runuser")) and not subprocess.run(
        ["runuser", "-u", "nobody", "--", "test", "-r", str(TREE / "Cargo.toml")]
    ).returncode


def as_ordinary_user(round_):
    """Run the `ORDINARY` tests as `nobody`, from the binaries that job `rust` built."""
    round_.now("rust", ORDINARY_STEP)
    began, log = time.monotonic(), HOME / "jobs/ordinary-user.log"
    with log.open("w") as out, tempfile.TemporaryDirectory() as home:
        shutil.chown(home, "nobody")
        built = subprocess.run(
            ["cargo", "test", "--locked", "--no-run", "--message-format=json"], cwd=TREE, env=round_.env,
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=out, text=True, start_new_session=True,
        )
        binaries = test_binaries(built.stdout)
        # Only these variables: the caller's name files that another user cannot read.
        env = {"PATH": round_.env["PATH"], "HOME": home, "TMPDIR": home, UNPRIVILEGED: "1"}
        ok = built.returncode == 0 and all([
            passes_as_nobody(binaries.get(target), test, env, out)
            for target, tests in ORDINARY.items() for test in tests
        ])
    round_.record("rust", ORDINARY_STEP, "passed" if ok else "failed", time.monotonic() - began, log, None)


def test_binaries(messages):
    """The test binary of each target, from Cargo's JSON messages."""
    found = {}
    for line in messages.splitlines():
        message = json.loads(line) if line.startswith("{") else {}
        if message.get("executable") and message["profile"]["test"]:
            found[message["target"]["name"]] = message["executable"]
    return found


def passes_as_nobody(binary, test, env, out):
    if not binary:
        print(f"error: no test binary for {test}", file=out, flush=True)
        return False
    run = subprocess.run(
        ["timeout", "300", "runuser", "-u", "nobody", "--", binary, test, "--nocapture"],
        cwd=TREE, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        text=True, start_new_session=True,
    )
    print(run.stdout, file=out, flush=True)
    if run.returncode == 0 and "1 passed" not in run.stdout:
        # A renamed test matches nothing, and its binary calls that a success.
        print(f"error: {test} did not run", file=out, flush=True)
        return False
    return run.returncode == 0


def reads_outputs(step, ids):
    """Whether a step uses what one of these earlier steps would have reported."""
    text = json.dumps([step.get("env"), step.get("run")])
    return any(re.search(rf"\bsteps\.{re.escape(name)}\.outputs\b", text) for name in ids)


def docker():
    return bool(shutil.which("docker")) and not subprocess.run(
        ["docker", "info"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
    ).returncode


def remove(path):
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path)
    else:
        path.unlink(missing_ok=True)


def contents(directory):
    """A mark for each entry of RUNNER_TEMP that changes with any file in it."""
    marks = {}
    for entry in os.scandir(directory):
        if entry.name in STEP_FILES:
            continue
        found, paths = [], [entry.path]
        if entry.is_dir(follow_symlinks=False):
            paths += (os.path.join(at, name) for at, dirs, files in os.walk(entry.path) for name in dirs + files)
        for path in paths:
            try:
                stat = os.lstat(path)
            except FileNotFoundError:
                continue
            # A directory differs when what it holds does. The rest of its data changes more often.
            file = () if S_ISDIR(stat.st_mode) else (stat.st_size, stat.st_ctime_ns, stat.st_ino)
            found.append((path, stat.st_mode, *file))
        marks[entry.name] = hash(tuple(sorted(found)))
    return marks


def end_leftovers():
    """Stop what earlier rounds left running: a server that made a session of its own, or a step
    whose round was killed. It holds its port or Cargo's lock. Every step gets this checkout as
    its GITHUB_WORKSPACE, so nothing else is stopped."""
    mark, ended = f"GITHUB_WORKSPACE={TREE}".encode(), []
    for entry in Path("/proc").glob("[0-9]*"):
        try:
            if int(entry.name) != os.getpid() and mark in (entry / "environ").read_bytes().split(b"\0"):
                os.kill(int(entry.name), signal.SIGKILL)
                ended.append(entry.name)
        except OSError:
            continue  # It ended meanwhile, or belongs to another user.
    return ended


def end_group(pid):
    try:
        os.killpg(pid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
        pass


def step_title(step, index):
    if step.get("name"):
        return step["name"]
    if step.get("run"):
        where = step.get("working-directory")
        return step["run"].strip().split("\n")[0][:80] + (f" ({where})" if where else "")
    return step.get("uses", f"step {index + 1}").split("@")[0]


# --- The round ---------------------------------------------------------------------------------


class Round:
    """The state every lane writes to, saved after each step so `wait` can read it."""

    def __init__(self, plan):
        self.plan, self.results, self.running = plan, [], {}
        self.idle, self.busy, self.cleaned = threading.Condition(), 0, False
        self.failed_only = plan["failed"]
        self.lock, self.once_lock, self.built = threading.Lock(), threading.Lock(), None
        self.once = {"./.github/actions/build-embedded-ui"}
        owner, repo = SLUG.split("/")
        same = {"id": 1, "full_name": SLUG}
        self.github = {
            "event_name": "pull_request", "repository": SLUG, "sha": plan["merge"],
            "ref": "refs/heads/ci-local", "head_ref": plan["branch"], "run_id": "0",
            "run_attempt": "1", "workspace": str(TREE), "token": os.environ.get("GH_TOKEN", ""),
            "event": {
                "repository": same,
                "pull_request": {
                    "number": "", "body": "", "labels": [],
                    "base": {"sha": plan["base"], "ref": "main", "repo": same},
                    "head": {"sha": plan["head"], "repo": same},
                },
            },
        }
        self.env = environment() | {
            "GITHUB_SHA": plan["merge"], "GITHUB_REPOSITORY": SLUG, "GITHUB_RUN_ID": "0",
            "GITHUB_REPOSITORY_OWNER": owner, "GITHUB_RUN_ATTEMPT": "1",
            "GITHUB_EVENT_NAME": "pull_request", "GITHUB_HEAD_REF": plan["branch"],
            "GITHUB_SERVER_URL": "https://github.com", "GITHUB_BASE_REF": "main", "GITHUB_WORKSPACE": str(TREE),
        }

    def wants(self, job, title):
        chosen = self.plan["steps"]
        if self.failed_only:
            return [job, title] in chosen
        return not chosen or any(text.lower() in title.lower() for text in chosen)

    def record(self, job, title, verdict, seconds, log, note):
        with self.lock:
            self.running.pop(job, None)
            self.results.append({
                "job": job, "step": title, "verdict": verdict, "seconds": round(seconds),
                "log": str(log) if log else None, "note": note,
            })
            self.save()

    def now(self, job, title):
        with self.lock:
            self.running[job] = title
            self.save()

    def disk_full(self):
        """End the round when the disk is nearly full: each later step would fail for that reason."""
        self.make_room()
        with self.lock:
            free = shutil.disk_usage(HOME).free / 1e9
            if free > STOP_GB:
                return False
            if not any(r["step"] == "free disk" for r in self.results):
                self.results.append({
                    "job": "ci-local", "step": "free disk", "verdict": "failed", "seconds": 0, "log": None,
                    "note": f"{free:.1f} GB left, so no further step ran. Free some and start again: "
                            f"{TREE / 'target'} holds this round's build, and `du -sh target` shows yours",
                })
                self.save()
            return True

    def make_room(self):
        """Once, when the disk gets low, remove the programs that a later build of this round replaced.
        The jobs build the tests with different features. Another lane's step may be running one of
        those programs, so wait for it. Holding the condition keeps the next one from starting."""
        with self.idle:
            if self.cleaned or shutil.disk_usage(HOME).free / 1e9 >= LOW_GB:
                return
            self.cleaned = True
            self.idle.wait_for(lambda: not self.busy)
            subprocess.run([sys.executable, "scripts/clean-target.py"], cwd=TREE)

    @contextlib.contextmanager
    def step(self):
        with self.idle:
            self.busy += 1
        try:
            yield
        finally:
            with self.idle:
                self.busy -= 1
                self.idle.notify_all()

    def save(self, done=False):
        state = self.plan | {
            "pid": os.getpid(), "results": self.results, "running": self.running, "done": done,
        }
        part = STATE.with_suffix(".part")
        part.write_text(json.dumps(state, indent=1))
        part.replace(STATE)

    def build_once(self, job, uses, title):
        """Every job starts by building the embedded UI. One checkout needs it once."""
        with self.once_lock:
            if self.built is None:
                self.once = set()
                self.built = job.run_action(uses, {}, job.contexts(), title)[0]
                self.once = {uses}
            return self.built

    def run(self, jobs, lanes):
        order = [name for name in jobs if name != "pages"]
        # The jobs share target/. Building it first keeps two lanes from waiting on Cargo's lock.
        first = Job("prepare", {"steps": [
            {"uses": "./.github/actions/build-embedded-ui"},
            {"name": "Build the workspace once", "run": "cargo build --locked"},
            # The programs it just replaced. No other step runs yet, so none of them is in use.
            {"name": "Remove what the build replaced", "run": "python3 scripts/clean-target.py"},
        ]}, self)
        if self.plan["build"]:
            wants, self.wants = self.wants, lambda *_: True
            first.run()
            self.wants = wants
        if first.failed:
            return

        def lane():
            while True:
                with self.lock:
                    if not order:
                        return
                    name = order.pop(0)
                try:
                    Job(name, jobs[name], self).run()
                except Exception as error:  # The other jobs go on, and this one must not go missing.
                    self.record(name, "ci-local itself", "failed", 0, None, repr(error))

        threads = [threading.Thread(target=lane) for _ in range(lanes)]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
        if self.plan["ordinary"] and self.wants("rust", ORDINARY_STEP) and not self.disk_full():
            as_ordinary_user(self)
        if "pages" in jobs:
            # Last and alone: it rewrites the tracked release list, which other jobs read.
            job = Job("pages", jobs["pages"], self)
            if cli := released_cli():
                job.env["SEIKIKA_STABLE_BIN"] = str(cli)
            job.run()
            git("checkout", "-q", "--", ".", cwd=TREE)


def released_cli():
    """The CLI of the newest release, which the docs site's Stable edition is built with. CI installs
    it with mise, from hosts that cloud sessions block. None leaves it to mise here too."""
    name = "seikika-cli-x86_64-unknown-linux-gnu"
    if (sys.platform, os.uname().machine) != ("linux", "x86_64"):
        return None
    try:
        tag = subprocess.run(
            ["gh", "api", f"repos/{SLUG}/releases/latest", "--jq", ".tag_name"],
            capture_output=True, text=True, check=True,
        ).stdout.strip()
        folder = HOME / "released" / tag
        if not (folder / name / "seikika").exists():
            folder.mkdir(parents=True, exist_ok=True)
            url = f"https://github.com/{SLUG}/releases/download/{tag}/{name}.tar.xz"
            for end in ("", ".sha256"):
                fetch = ["curl", "-fsSL", "--retry", "3", "--retry-all-errors", "--max-time", "90", "-o", f"{name}.tar.xz{end}"]
                subprocess.run([*fetch, url + end], cwd=folder, check=True)
            subprocess.run(["sha256sum", "--check", "--quiet", f"{name}.tar.xz.sha256"], cwd=folder, check=True)
            subprocess.run(["tar", "-xJf", f"{name}.tar.xz", f"{name}/seikika"], cwd=folder, check=True)
    except (OSError, subprocess.CalledProcessError) as error:
        print(f"ci-local: no released CLI: {error}", file=sys.stderr)
        return None
    return folder / name / "seikika"


def environment():
    """The caller's environment plus what the setup actions give a job on GitHub."""
    env = dict(os.environ)
    tools = [TOOLS / "python/bin", TOOLS / "node/bin", TOOLS]
    # A runner has no build output on PATH. A `target/debug` of the caller would give the steps
    # programs that were built from another commit.
    callers = [p for p in env["PATH"].split(":") if Path(p).parent.name != "target"]
    env["PATH"] = ":".join([*map(str, tools), *callers])
    env |= {
        "CI": "true", "MISE_OFFLINE": "1", "MISE_TASK_RUN_AUTO_INSTALL": "false",
        "MISE_TRUSTED_CONFIG_PATHS": str(TREE), "MISE_CEILING_PATHS": str(HOME),
        "ASTRO_TELEMETRY_DISABLED": "1", "SEIKIKA_ASSESSMENT_SECONDS": "900",
        # Incremental sessions of a round are never used again, and they fill the disk.
        "CARGO_INCREMENTAL": "0",
        # Line tables take most of target/, and only the line numbers of a backtrace need them.
        "CARGO_PROFILE_DEV_DEBUG": "0",
    }
    env.pop("CARGO_TARGET_DIR", None)
    if CHROMIUM.exists():
        # The service catalog's acceptance script reads the second name.
        for name in ("PLAYWRIGHT_CHROMIUM_EXECUTABLE", "SEIKIKA_CHROMIUM"):
            env.setdefault(name, str(CHROMIUM))
    return env


# --- Commands ----------------------------------------------------------------------------------


def git(*args, cwd=None, check=True):
    done = subprocess.run(["git", *args], cwd=cwd or ROOT, capture_output=True, text=True)
    if check and done.returncode:
        raise SystemExit(f"ci-local: git {args[0]} failed: {done.stderr.strip() or done.stdout.strip()}")
    return done.stdout.strip() if check else done


def merge_commit(base, head):
    """The commit GitHub would test: HEAD merged into the base."""
    merged = git("merge-tree", "--write-tree", "--name-only", base, head, check=False)
    if merged.returncode:
        if merged.returncode != 1:
            raise SystemExit(f"ci-local: git merge-tree failed: {merged.stderr.strip()}")
        files = merged.stdout.split("\n\n")[0].split("\n")[1:]
        raise SystemExit(
            "ci-local: HEAD conflicts with the base, so CI would not start. Merge the base first. "
            "Conflicts: " + ", ".join(files)
        )
    tree = merged.stdout.split("\n")[0]
    return git("commit-tree", tree, "-p", base, "-p", head, "-m", "ci-local: HEAD merged into the base")


def jobs_of(read):
    """The jobs GitHub runs for a pull request, from the workflows that `read(path)` returns."""
    return yaml.safe_load(read(WORKFLOW))["jobs"] | {"pages": yaml.safe_load(read(PAGES))["jobs"]["build"]}


def selected(jobs, wanted, everything, base):
    """Map each job that runs to its steps, and each that does not to the reason."""
    run, left = {}, {}
    unknown = set(wanted) - set(jobs)
    if unknown:
        raise SystemExit(f"ci-local: no job {sorted(unknown)[0]!r}; see `list`")
    chosen = {}
    if not everything and not wanted:
        out = subprocess.run(
            [sys.executable, "scripts/ci-changes.py", "--base", base],
            cwd=ROOT, capture_output=True, text=True,
        )
        if out.returncode:
            raise SystemExit(f"ci-local: ci-changes.py failed: {out.stderr.strip()}")
        chosen = dict(line.split("=") for line in out.stdout.split())
    for name, spec in jobs.items():
        if name in ELSEWHERE:
            left[name] = ELSEWHERE[name]
        elif wanted and name not in wanted:
            continue
        elif chosen.get(name) == "false":
            left[name] = "no input changed"
        elif name in DOCKER_JOBS and not docker():
            left[name] = NO_DOCKER
        else:
            run[name] = spec
    return run, left


def read_state():
    try:
        return json.loads(STATE.read_text())
    except (OSError, ValueError):
        return None


def alive(state):
    if not state or state["done"]:
        return False
    try:
        os.kill(state["pid"], 0)
    except (ProcessLookupError, PermissionError):
        return False
    return True


def forget_packaged(target, sources, crates):
    """Make Cargo compile the packaged crates again. "Verify the crates.io archives" builds each one
    against the others, which Cargo unpacks as crates of a registry. Such a crate counts as unchanged
    while its version is the same, so a later commit would be checked against an earlier one.
    A deleted target/ no longer says where the copies are, so they are also found by name."""
    ours = re.compile(rf"(?:{'|'.join(map(re.escape, crates))})-[0-9]")
    copies = {entry.parent for entry in sources.glob("-*/*") if ours.match(entry.name)}
    for listed in target.glob("*/deps/*.d"):
        found = PACKAGED.search(listed.read_text(errors="replace"))
        if found:
            copies.add(Path(found[0]))
            # Cargo builds what has no fingerprint. Its name ends in the same hash.
            mark = listed.stem.rpartition("-")[2]
            for kept in (listed.parents[1] / ".fingerprint").glob(f"*-{mark}"):
                shutil.rmtree(kept)
    for copy in copies:
        shutil.rmtree(copy, ignore_errors=True)


def install_image_tools():
    """Install what GitHub's image has and this machine lacks. Returns what could not be installed."""
    missing = [package for command, package in IMAGE_TOOLS.items() if not shutil.which(command)]
    if not missing:
        return []
    # A new container has no package lists, so the first install fails without an update. An update
    # can fail for a source that has nothing to do with these packages, so only the install decides.
    allowed = os.geteuid() == 0 and shutil.which("apt-get")
    if allowed:
        subprocess.run(["apt-get", "update"], stdout=subprocess.DEVNULL)
    if not allowed or subprocess.run(
        ["apt-get", "install", "-y", *missing], stdout=subprocess.DEVNULL
    ).returncode:
        return [f"install {', '.join(missing)} first, which GitHub's runners have"]
    print(f"installed {', '.join(missing)}, as GitHub's runners have")
    return []


def install_node():
    """Some checks use what only CI's major version of Node has, such as mkdtempDisposableSync."""
    here = subprocess.run(["node", "--version"], capture_output=True, text=True) if shutil.which("node") else None
    if here and here.stdout.startswith(f"v{NODE.split('.')[0]}."):
        return
    target = TOOLS / "node"
    if (target / ".version").exists() and (target / ".version").read_text() == NODE:
        return
    url = f"https://nodejs.org/dist/v{NODE}/node-v{NODE}-linux-x64.tar.gz"
    archive = TOOLS / "node.tar.gz"
    subprocess.run(["curl", "-fsSL", "--retry", "3", "-o", str(archive), url], check=True)
    if hashlib.sha256(archive.read_bytes()).hexdigest() != NODE_SHA256:
        archive.unlink()
        raise SystemExit(f"ci-local: {url} does not have the pinned SHA-256")
    shutil.rmtree(target, ignore_errors=True)
    target.mkdir()
    subprocess.run(["tar", "-xzf", str(archive), "-C", str(target), "--strip-components=1"], check=True)
    archive.unlink()
    (target / ".version").write_text(NODE)
    print(f"installed node {NODE}, as CI has")


def prepare(merge):
    """Check the commit out, free the disk an earlier round used, and install the shared tools."""
    if git("rev-parse", "--is-shallow-repository") == "true":
        # Some rehearsals replay old merges, and ci.yml's checkout has the history they need.
        git("fetch", "--quiet", "--unshallow", "origin")
    # CI's checkout has every tag, and the docs site reads the newest release's.
    fetched = subprocess.run(["git", "fetch", "--quiet", "--tags", "origin"], cwd=ROOT, capture_output=True, text=True)
    if fetched.returncode:
        print(f"ci-local: could not fetch tags: {fetched.stderr.strip()}", file=sys.stderr)
    if not (TREE / ".git").exists():
        git("worktree", "prune")
        git("worktree", "add", "--detach", "--force", str(TREE), merge)
    else:
        # Ignored files (target/, node_modules/) stay: they are the cache of the next round.
        git("reset", "--hard", "-q", cwd=TREE)
        git("clean", "-fdq", cwd=TREE)
        git("checkout", "--detach", "-q", merge, cwd=TREE)
    if (TREE / "target").exists():
        subprocess.run([sys.executable, "scripts/clean-target.py"], cwd=TREE, check=True)
    cargo_home = Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo")
    forget_packaged(TREE / "target", cargo_home / "registry/src", [p.parent.name for p in TREE.glob("crates/*/Cargo.toml")])
    free, needed = room()
    missing = install_image_tools()
    if free < needed:
        missing.append(
            f"{free:.0f} GB free, and a round needs about {needed}. Free some first: "
            f"python3 scripts/clean-target.py, or delete {TREE / 'target'} and `target` here"
        )
    if missing:
        raise SystemExit("\n".join(f"ci-local: {what}" for what in missing))
    subprocess.run(["bash", "scripts/ci-tools.sh", str(TOOLS), "mise"], cwd=TREE, check=True)
    if not (TOOLS / "python/bin/python3").exists():
        subprocess.run(
            [sys.executable, "-m", "venv", "--system-site-packages", str(TOOLS / "python")], check=True
        )
    install_node()
    pinned = re.search(r'^ruff = "(.+)"$', (TREE / "mise.toml").read_text(), re.M)[1]
    if found := other_ruff(pinned, environment()["PATH"]):
        print(f"ci-local: {found}, but mise.toml pins {pinned}, so the Python checks can fail", file=sys.stderr)


def room():
    """The free disk, and what a round needs of it. When it is short, delete the programs that earlier
    rounds linked: another commit links nearly all of them anew, and both sets would stay until the
    next round. Libraries of every version that was ever built stay too, so delete the whole build
    when only that makes a round fit."""
    def free():
        return shutil.disk_usage(HOME).free / 1e9

    build = [TREE / "target" / name for name in ("debug", "coverage")]
    if not build[0].exists():
        return free(), FREE_GB
    if free() < FREE_GB:
        for file in (TREE / "target").glob("**/deps/*"):
            if "." not in file.name and file.is_file() and os.access(file, os.X_OK):
                file.unlink()
    if free() < FREE_GB_AGAIN:
        held = sum(f.lstat().st_size for folder in build for f in folder.rglob("*")) / 1e9
        if free() + held < FREE_GB:
            return free(), FREE_GB_AGAIN
        print(f"ci-local: {free():.0f} GB free, so this round deletes its old build ({held:.0f} GB) and builds anew")
        for folder in build:
            shutil.rmtree(folder, ignore_errors=True)
        return free(), FREE_GB
    return free(), FREE_GB_AGAIN


def other_ruff(pinned, path):
    """The ruff that the steps would find first, when it is not the pinned one."""
    program = shutil.which("ruff", path=path)
    if not program:
        return None
    version = subprocess.run([program, "--version"], capture_output=True, text=True).stdout.split()[-1:]
    return None if version == [pinned] else f"{program} is ruff {' '.join(version) or 'of unknown version'}"


def start(args):
    if alive(read_state()):
        raise SystemExit("ci-local: a round is running; use `wait` or `stop`")
    last = read_state()
    if args.failed:
        if not last:
            raise SystemExit("ci-local: no earlier round, so there is nothing to run again")
        steps = [[r["job"], outer(r["step"])] for r in last["results"]
                 if r["verdict"] == "failed" and r["job"] != "ci-local"]
        filled = any(r["job"] == "ci-local" for r in last["results"])
        ended = last["done"] and not last.get("stopped") and not filled
        old = jobs_of(lambda path: git("show", f"{last['merge']}:{path}"))
        if not ended:
            steps += [step for step in never_ran(last, old) if step not in steps]
        if not steps:
            raise SystemExit("ci-local: no step failed in the last round")
        args.job = sorted({job for job, _ in steps if job != "prepare"})
        if not args.job:
            raise SystemExit("ci-local: the build failed, so no job ran; use `start` without --failed")
    else:
        steps = args.step
    if git("status", "--porcelain"):
        print("ci-local: files you have not committed are not tested", file=sys.stderr)
    base, head = git("rev-parse", f"{args.base}^{{commit}}"), git("rev-parse", "HEAD")
    merge = merge_commit(base, head)
    jobs = jobs_of(lambda path: git("show", f"{merge}:{path}"))
    # A round that was stopped may not have built its own commit.
    built = (TREE / "target/debug/seikika").exists()
    build = not args.failed or merge != last["merge"] or not ended or not built
    more, gone, anew = {}, {}, []
    if args.failed:
        first = builds(jobs, steps) if build else []
        for name in args.job:
            chosen, also = ([title for job, title in found if job == name] for found in (steps, first))
            same = old.get(name) == jobs.get(name)
            more[name], gone[name] = repeat(name, jobs.get(name, {}), chosen, also, same)
            if gone[name] is None:
                anew.append(name)
                gone[name] = []
            steps = steps + [[name, title] for title in more[name]]
    run, left = selected(jobs, args.job, args.all, base)
    HOME.mkdir(parents=True, exist_ok=True)
    if ended := end_leftovers():
        print(f"ci-local: stopped {len(ended)} processes that an earlier round left running")
    if not args.failed:
        # Gigabytes of an earlier round, which must not count in the check for free disk.
        shutil.rmtree(HOME / "jobs", ignore_errors=True)
    prepare(merge)
    ordinary = os.geteuid() == 0 and "rust" in run
    if ordinary and not ordinary_can_read():
        ordinary = False
        left |= {test: "cannot run as root" for tests in ORDINARY.values() for test in tests}
    for name in anew:
        shutil.rmtree(HOME / "jobs" / name, ignore_errors=True)
    plan = {
        "merge": merge, "base": base, "base_ref": args.base, "head": head, "failed": args.failed, "steps": steps,
        "build": build, "ordinary": ordinary, "branch": git("rev-parse", "--abbrev-ref", "HEAD"), "left": left, "jobs": list(run),
        "gone": gone, "began": time.time(),
    }
    STATE.write_text(json.dumps(plan | {"pid": 0, "results": [], "running": {}, "done": False}))
    with (HOME / "round.log").open("w") as log:
        child = subprocess.Popen(
            [sys.executable, str(Path(__file__).resolve()), "_run", str(args.lanes)],
            cwd=HOME, stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True,
        )
    STATE.write_text(json.dumps(plan | {"pid": child.pid, "results": [], "running": {}, "done": False}))
    if args.failed and filled:
        print(f"The disk filled in the last round, so this one also runs what never ran: {len(steps)} steps")
    print(f"Testing {head[:8]} merged into {base[:8]}: {', '.join(run)}")
    if args.step and not args.failed:
        for name, count in left_out(run, args.step).items():
            print(f"  {name}: leaves out {count} earlier steps, and the chosen ones may need what they prepare. "
                  f"If one fails, run the whole job before you trust it: --job {name}")
    for name, titles in more.items():
        if titles:
            print(f"  {name}: also repeats {len(titles)} steps that the failed ones depend on")
    for name, why in left.items():
        print(f"  not run: {name} ({why})")
    print("Next: python3 scripts/ci-local.py wait")
    return 0


def left_out(jobs, texts):
    """How many steps with a script `--step` leaves out before the last one it chooses, by job."""
    found = {}
    for name, job in jobs.items():
        listed = job.get("steps") or []
        chosen = [any(text.lower() in step_title(step, index).lower() for text in texts)
                  for index, step in enumerate(listed)]
        last = max((index for index, wanted in enumerate(chosen) if wanted), default=0)
        count = sum(not wanted and "run" in step for wanted, step in zip(chosen[:last], listed))
        if count:
            found[name] = count
    return found


def builds(jobs, steps):
    """The builds that come before one of these steps in its job. The checkout still has what an
    earlier commit built, and a step that reads it would judge that commit."""
    found = []
    for name, job in jobs.items():
        listed = job.get("steps") or []
        titles = [step_title(step, index) for index, step in enumerate(listed)]
        last = max((titles.index(t) for wanted, t in steps if wanted == name and t in titles), default=0)
        found += [[name, title] for title, step in zip(titles[:last], listed)
                  if BUILD.match((step.get("run") or "").strip())]
    return found


def never_ran(last, jobs):
    """The steps that a round had not finished when it was stopped or the disk filled."""
    chosen, ran = last["steps"], {(r["job"], outer(r["step"])) for r in last["results"]}

    def wanted(name, title):
        if last["failed"]:
            return [name, title] in chosen
        return not chosen or any(text.lower() in title.lower() for text in chosen)

    left = []
    for name in last["jobs"]:
        kept = saved(name)
        if kept.get("done") == last["began"]:
            continue
        titles = [step_title(step, index) for index, step in enumerate(jobs[name].get("steps") or [])]
        # `repeat` begins a job again when one of its steps was killed.
        left += [[name, title] for title in titles
                 if wanted(name, title) and (kept.get("running") or (name, title) not in ran)]
    if last["ordinary"] and ("rust", ORDINARY_STEP) not in ran and wanted("rust", ORDINARY_STEP):
        left.append(["rust", ORDINARY_STEP])
    return left


def repeat(name, job, chosen, also=(), same=True):
    """The steps of a job to run besides the chosen ones, and the files of RUNNER_TEMP to remove
    first, so that these find what they found the first time. A job goes on after a failure, so
    later steps may have changed them. `also` are steps to run if a chosen one comes after them, and
    `same` says that the job has the steps of the last round.
    None in place of the files means that the job must begin again with nothing."""
    titles = [step_title(step, index) for index, step in enumerate(job.get("steps") or [])]
    kept = saved(name)
    if not same or kept.get("running") or "touched" not in kept or set(chosen) - {*titles, ORDINARY_STEP}:
        # The job is another one now, a step was killed half-way, or too little is known.
        return [title for title in titles if title not in chosen], None
    touched = [set(kept["touched"].get(title, [])) for title in titles]
    last = max((titles.index(title) for title in chosen if title in titles), default=-1)
    # What a step gave belongs to the commit of the last round, and some of it is pinned to that.
    also = {*also, *kept["gives"]}
    run = {n for n in range(last + 1) if titles[n] in chosen or titles[n] in also}
    gone, size = set(), -1
    while size != len(run):
        size = len(run)
        for n in run:
            # A step that runs again starts without the files it changed, and without those that
            # were there when it ran and are not what they were.
            gone |= touched[n] | set().union(*touched[:n]) & set().union(*touched[n + 1:])
            if titles[n] in chosen:
                gone |= set().union(*touched[n + 1:])
        run |= {n for n in range(last + 1) if touched[n] & gone}
    return [titles[n] for n in sorted(run) if titles[n] not in chosen], sorted(gone)


def saved(job):
    """What an earlier round kept of a job."""
    try:
        return json.loads((HOME / "jobs" / job / "saved.json").read_text())
    except (OSError, ValueError):
        return {}


def outer(title):
    """The step of the job, for a title that also names a step of a local action."""
    return title.split(" / ")[0]


def run_round(args):
    plan = read_state()
    jobs = jobs_of(lambda path: (TREE / path).read_text())
    round_ = Round({k: plan[k] for k in plan if k not in ("pid", "results", "running", "done")})
    # An error here leaves the round unfinished, and `wait` says so.
    round_.run({name: jobs[name] for name in plan["jobs"]}, args.lanes)
    round_.save(done=True)
    return 0


def first_error(log):
    """The line of a log that most likely says what went wrong, and the end of the log."""
    lines = [
        re.sub(r"\x1b\[[0-9;]*m", "", line).rstrip()
        for line in Path(log).read_text(errors="replace").splitlines()
    ]
    lines = [line for line in lines if line]
    # mise's own "task failed" line and a passing test whose name has "error" in it say nothing.
    sign = re.compile(
        r"^(?i:error|fail|fatal)\b|^not ok |\bFAILED\b|\bpanicked at\b|No space left|\w*Error\b.*:|::error"
        r"|Permission denied|^✗|regression\(s\) against"
    )
    found = (n for n, line in enumerate(lines) if sign.search(line) and not line.endswith("task failed"))
    at = next(found, None)
    if at is None:
        return None, lines[-3:]
    # A ratchet names what got worse on one line and why on the next.
    first = " ".join(line.strip() for line in lines[at:at + (2 if lines[at].startswith("✗") else 1)])
    return first, lines[-3:]


def show(state, seen):
    for result in state["results"][seen:]:
        minutes, seconds = divmod(result["seconds"], 60)
        print(f"{result['verdict']:<8} {minutes}:{seconds:02d}  {result['job']}: {result['step']}")
        if result["note"]:
            print(f"           {result['note']}")
        if result["verdict"] == "failed" and result["log"]:
            first, last = first_error(result["log"])
            for line in dict.fromkeys([first, *last] if first else last):
                print(f"           | {line[:200]}")
            print(f"           {result['log']}")
    return len(state["results"])


def wait(args):
    state, until = read_state(), time.monotonic() + args.minutes * 60
    if not state:
        print("ci-local: no round; begin one with `start`", file=sys.stderr)
        return 2
    while True:
        # Read `alive` first: the round writes its last state before it ends.
        running = alive(state)
        state = read_state() or state
        failed = [r for r in state["results"] if r["verdict"] == "failed"]
        if not running or time.monotonic() > until:
            break
        time.sleep(2)
    # Each call shows what is new, so a long round does not repeat its results.
    mark = HOME / "shown.json"
    shown = json.loads(mark.read_text()) if mark.exists() else {}
    seen = show(state, shown.get("count", 0) if shown.get("began") == state["began"] else 0)
    mark.write_text(json.dumps({"began": state["began"], "count": seen}))
    spent = f"{(time.time() - state['began']) / 60:.0f} minutes"
    if running:
        for job, title in state["running"].items():
            print(f"running        {job}: {title}")
        # Again in each call: an earlier one may have shown the failure to nobody.
        for result in failed:
            print(f"failed so far  {result['job']}: {result['step']} ({result['log'] or 'no log'})")
        print(f"Still running after {spent}, {len(failed)} failed so far. Run `wait` again.")
        return 3
    if state.get("stopped"):
        print("The round was stopped, so some steps did not run. "
              "To run them and what failed: python3 scripts/ci-local.py start --failed")
        return 1
    if not state["done"]:
        print(f"The round ended early; see {HOME / 'round.log'}")
        return 1
    skipped = sum(r["verdict"] == "not run" for r in state["results"])
    passed = sum(r["verdict"] == "passed" for r in state["results"])
    for name, why in state["left"].items():
        print(f"not run        {name} ({why})")
    print(f"{passed} steps passed, {len(failed)} failed, {skipped} could not run here.")
    if failed:
        print("Failed: " + "; ".join(f"{r['job']}: {r['step']}" for r in failed))
        print("After a fix is committed: python3 scripts/ci-local.py start --failed")
    behind = moved(state)
    if behind:
        print(f"ci-local: {behind}")
    return 1 if failed or not passed else 0


def moved(state):
    """What to do when the base has commits that the round did not test, or None. GitHub tests the
    merge with the newest base, and a merge without conflicts can still fail."""
    ref = state.get("base_ref") or ""
    if not ref.startswith("origin/"):
        return None
    if subprocess.run(["git", "fetch", "--quiet", "origin", ref.removeprefix("origin/")], cwd=ROOT).returncode:
        return f"could not ask GitHub whether {ref} moved"
    now = git("rev-parse", ref)
    if now == state["base"]:
        return None
    paths = git("diff", "--name-only", state["base"], now)
    chosen = subprocess.run(
        [sys.executable, "scripts/ci-changes.py", "--paths", "-"], cwd=ROOT, input=paths, capture_output=True,
        text=True,
    ).stdout.split()
    jobs = [line.removesuffix("=true") for line in chosen if line.endswith("=true")]
    count = git("rev-list", "--count", f"{state['base']}..{now}")
    return (
        f"{ref} moved since this round: {count} new commit(s), up to {now[:8]}. Merge it and test again. "
        f"Its files are read by the jobs that score the whole repository"
        + (f" and by {', '.join(jobs)}" if jobs else "")
    )


def ready(_args):
    """Whether the last round still speaks for what a push would send."""
    state = read_state()
    if not state:
        print("ci-local: no round; begin one with `start`")
        return 1
    failed = [r for r in state["results"] if r["verdict"] == "failed"]
    reasons = [
        (alive(state) or not state["done"] or state.get("stopped")) and "the last round did not end",
        failed and f"{len(failed)} step(s) failed in the last round",
        state["head"] != git("rev-parse", "HEAD") and f"the last round tested {state['head'][:8]}, not HEAD",
        git("status", "--porcelain") and "some files are not committed",
        moved(state),
    ]
    for reason in filter(None, reasons):
        print(f"ci-local: {reason}")
    if any(reasons):
        return 1
    if state["failed"]:
        print("ci-local: the last round repeated only what had failed; the other steps ran before that fix")
    print(f"ci-local: {state['head'][:8]} passed with the newest {state.get('base_ref') or 'base'}")
    return 0


def stop(_args):
    state = read_state()
    if not alive(state):
        print("ci-local: no round is running")
        return 0
    children = subprocess.run(
        ["ps", "-o", "pid=", "--ppid", str(state["pid"])], capture_output=True, text=True
    ).stdout.split()
    os.kill(state["pid"], signal.SIGKILL)
    for pid in children:
        end_group(int(pid))
    end_leftovers()
    # A step may have ended meanwhile.
    STATE.write_text(json.dumps((read_state() or state) | {"done": True, "stopped": True}))
    print("ci-local: stopped")
    return 0


def fingerprint():
    """Changes when a pinned tool may have changed, or when the CLI that installs some appears."""
    digest = hashlib.sha256(f"{NODE} {(ROOT / 'target/debug/seikika').exists()}".encode())
    for name in ("scripts/ci-tools.sh", "scripts/self-report.sh", "scripts/requirements-report.txt",
                 "scripts/requirements-yamark.txt", ".seikika/seikika.yaml"):
        digest.update((ROOT / name).read_bytes())
    return digest.hexdigest()


def run_command(args):
    command = args.command_line[1:] if args.command_line[:1] == ["--"] else args.command_line
    if not command and not args.print_env:
        raise SystemExit("ci-local: exec needs a command, such as `exec -- mise run check`")
    mark = TOOLS / ".exec"
    if not mark.exists() or mark.read_text() != fingerprint():
        TOOLS.mkdir(parents=True, exist_ok=True)
        whole = True
        tools = ["bash", "scripts/ci-tools.sh", str(TOOLS), "openfga"]
        built = (ROOT / "target/debug/seikika").exists()
        if not built:
            # self-report.sh installs ruff, zizmor and the rest through the built CLI.
            tools += ["mise", "vale", "actionlint", "shellcheck", "shfmt", "bats", "ocr", "fga", "gofmt"]
        setup = [tools]
        if built:
            setup.append(["bash", "scripts/self-report.sh", "--setup-only", "--print-env"])
        else:
            print("ci-local: no CLI in target/debug, so ruff, zizmor and yamark are missing; "
                  "`mise run build` makes it", file=sys.stderr)
        for step in setup:
            log = subprocess.run(
                step, cwd=ROOT, env=os.environ | {"SEIKIKA_CI_TOOLS": str(TOOLS)},
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
            )
            if log.returncode:
                # The command may need none of these, so say what is missing and let it decide.
                whole = False
                lacking = [line for line in log.stdout.splitlines() if re.match(r"MISSING |WRONG ", line)]
                sys.stderr.write("\n".join(lacking or log.stdout.splitlines()[-20:]) + "\n")
                print("ci-local: running the command without these pinned tools", file=sys.stderr)
        install_node()
        if whole:
            mark.write_text(fingerprint())
    free = shutil.disk_usage(ROOT).free / 1e9
    if free < FREE_GB / 2:
        print(f"ci-local: {free:.0f} GB free; python3 scripts/clean-target.py frees old build output",
              file=sys.stderr)
    env = environment() | {
        "MISE_TRUSTED_CONFIG_PATHS": str(ROOT), "MISE_CEILING_PATHS": str(ROOT.parent),
        "OSV_SCANNER_LOCAL_DB_CACHE_DIRECTORY": str(TOOLS),
        "SEIKIKA_OPENFGA_BIN": str(TOOLS / "openfga"), "SEIKIKA_REQUIRE_OPENFGA": "1",
    }
    env["PATH"] = f"{ROOT / 'target/debug'}:{env['PATH']}"
    # These belong to a round. Here the caller's own choice stands.
    for name in ("CI", "CARGO_INCREMENTAL", "CARGO_PROFILE_DEV_DEBUG", "CARGO_TARGET_DIR"):
        env.pop(name, None)
        if name in os.environ:
            env[name] = os.environ[name]
    if args.print_env:
        print("\n".join(f"export {name}={shlex.quote(value)}" for name, value in sorted(env.items())
                        if os.environ.get(name) != value))
        return 0
    try:
        return subprocess.run(command, env=env).returncode
    except FileNotFoundError:
        raise SystemExit(f"ci-local: no command {command[0]!r}") from None


def list_steps(args):
    base = git("rev-parse", f"{args.base}^{{commit}}")
    run, left = selected(jobs_of(lambda path: (ROOT / path).read_text()), [], False, base)
    for name, spec in run.items():
        print(name)
        for index, step in enumerate(spec["steps"]):
            if (step.get("uses") or "").split("@")[0] not in PREPARED:
                print(f"  {step_title(step, index)}")
    for name, why in left.items():
        print(f"{name}: not run, {why}")
    return 0


def main(argv=None):
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    commands = parser.add_subparsers(dest="command", required=True)
    begin = commands.add_parser("start", help="begin a round in the background")
    begin.add_argument("--base", default="origin/main", help="the branch the pull request targets")
    begin.add_argument("--job", action="append", default=[], help="only this job (repeatable)")
    begin.add_argument("--step", action="append", default=[], help="only steps whose title has this text")
    begin.add_argument("--all", action="store_true", help="also jobs whose inputs did not change")
    begin.add_argument("--failed", action="store_true",
                       help="only the steps that failed last time, and those that prepare or build what they read")
    begin.add_argument("--lanes", type=int, default=max(1, (os.cpu_count() or 2) // 2),
                       help="jobs to run side by side (default: half the CPUs; more makes timed tests fail)")
    begin.set_defaults(run=start)
    waiting = commands.add_parser("wait", help="show the results, waiting for the round to end")
    waiting.add_argument("--minutes", type=float, default=9, help="give up waiting after this long")
    waiting.set_defaults(run=wait)
    commands.add_parser(
        "ready", help="just before a push: did the last round test this commit with the newest base?"
    ).set_defaults(run=ready)
    commands.add_parser("stop", help="end the running round").set_defaults(run=stop)
    listing = commands.add_parser("list", help="show the jobs and steps `start` would run")
    listing.add_argument("--base", default="origin/main")
    listing.set_defaults(run=list_steps)
    one = commands.add_parser("exec", help="run one command here with CI's tools and settings")
    one.add_argument("command_line", nargs=argparse.REMAINDER)
    one.set_defaults(run=run_command, print_env=False)
    commands.add_parser("env", help="print what `exec` sets as `export` lines").set_defaults(
        run=run_command, command_line=[], print_env=True)
    hidden = commands.add_parser("_run")
    hidden.add_argument("lanes", type=int)
    hidden.set_defaults(run=run_round)
    args = parser.parse_args(argv)
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main())
