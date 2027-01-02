#!/usr/bin/env python3
"""Choose the ci.yml jobs a pull request's changes can affect.

    python3 scripts/ci-changes.py --base origin/main     # the jobs this branch would run
    mise run check:ci-changes HEAD^1                     # in CI, on the pull request's merge commit
    python3 scripts/ci-changes.py --all                  # every job
    git diff --name-only A B | python3 scripts/ci-changes.py --paths -
    mise run check:workflow-changes .github/workflows/image-rehearsal.yml HEAD^1

Each gated job in .github/workflows/ci.yml reads a known set of files (JOBS below). A pull request
runs a gated job only when one of its changed files is among them. The jobs that score or test the
whole repository (`rust`, `rust-rehearsals`, `rust-self-portal`, `rust-workspace`) run on every
change, and pushes to main run everything. When in doubt a pattern is wider, not narrower: a job
that runs for nothing costs a runner, a job skipped for something lands a failure on main.

Some inputs are read from the repository rather than listed here:
- ci.yml itself: a job runs when its own block changed. A change to the file's header or to the
  `changes` or `merge-readiness` job, or a job added or removed, runs every job.
- mise.toml: a job runs when a task it calls changed (`mise run TASK` in its block or in the local
  actions it uses, followed through the tasks those tasks call). A change outside [tasks] runs
  every job.
- local actions: a change under `.github/actions/NAME` or `actions/NAME` runs the jobs that use it,
  directly or through another local action.
- example portals include standards packages by relative path (`package: ../../packages/x`), so a
  job that reads an example also reads every package it includes, followed transitively.
- the `ui` job records evidence for the PR assessment routes in .seikika/assessment-pr.json that
  name its checks (report-states, module-coupling), so it runs when one of those routes matches.

ci.yml and mise.toml are compared with their versions at the merge base, so with --paths, which
has no base, a change to either runs every job, as does a change to this script.

--workflow FILE decides instead whether another workflow, started by its `pull_request.paths`,
should run, and prints `run=true|false`. GitHub starts it for any change to a listed file, and a
listed mise.toml is the one this script reads more closely: as for a ci.yml job, only a change
outside [tasks] or to a task the workflow runs (through its local actions too) counts. Any other
changed file matching a listed path runs it.

Prints `JOB=true|false`, one line per gated job, which is the form $GITHUB_OUTPUT takes, and with
--explain the reason for each job on stderr. Exit status: 0, or 2 on a usage error or when git
cannot list the changes.
"""

import argparse
from fnmatch import fnmatchcase
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
CI = ".github/workflows/ci.yml"

# A change to the selector runs everything, so a new rule is tried against the full suite.
EVERY_JOB = ["scripts/ci-changes.py"]

# Jobs of ci.yml that decide which others run, or judge them: a change to either runs everything.
CONTROL_JOBS = {"changes", "merge-readiness", "inspect-capacity"}

# Jobs of ci.yml independent of path selection. npm-candidate applies only to
# the release PR identity. observation-shadow requires a same-repository PR.
ALWAYS = {
    "rust", "rust-rehearsals", "rust-self-portal", "rust-workspace",
    "npm-candidate", "observation-shadow",
}

# The Rust workspace, as `cargo build` reads it.
RUST_ROOT = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo/**"]
RUST = ["crates/**"] + RUST_ROOT


class Crates:
    """The workspace crates a job builds with `cargo build -p`, and their path dependencies.

    `dev` adds the named crates' own dev-dependencies, for a job that builds their examples or tests.
    """

    def __init__(self, *packages, dev=False):
        self.packages, self.dev = packages, dev

    def patterns(self, root):
        manifests = {}
        for manifest in sorted(root.glob("crates/*/Cargo.toml")):
            data = tomllib.loads(manifest.read_text())
            manifests[data["package"]["name"]] = (
                manifest.parent.relative_to(root).as_posix(),
                data,
            )
        shared = (
            tomllib.loads((root / "Cargo.toml").read_text())
            .get("workspace", {})
            .get("dependencies", {})
        )
        found, queue = set(), list(self.packages)
        while queue:
            name = queue.pop()
            if name in found or name not in manifests:
                continue
            found.add(name)
            data = manifests[name][1]
            sections = ["dependencies", "build-dependencies"]
            if self.dev and name in self.packages:
                sections.append("dev-dependencies")
            targets = [data] + list(data.get("target", {}).values())
            for table in targets:
                for section in sections:
                    for key, spec in table.get(section, {}).items():
                        if not isinstance(spec, dict):
                            continue
                        source = shared.get(key, {}) if spec.get("workspace") else spec
                        if isinstance(source, dict) and "path" in source:
                            queue.append(
                                spec.get("package") or source.get("package") or key
                            )
        missing = set(self.packages) - set(manifests)
        if missing:
            raise SystemExit(
                f"ci-changes: no workspace crate named {sorted(missing)[0]}"
            )
        return RUST_ROOT + [f"{manifests[name][0]}/**" for name in sorted(found)]


# The npm workspace. build-embedded-ui runs `pnpm install --frozen-lockfile` and `pnpm build`
# (the portal UI and the offline report) before cargo embeds the result; it does not build the site.
NPM_ROOT = [
    "package.json",
    "pnpm-lock.yaml",
    "pnpm-workspace.yaml",
    ".npmrc",
    "scripts/release/package.json",
]
NPM = ["npm/**"] + NPM_ROOT
EMBEDDED_UI = NPM_ROOT + [
    "npm/design/**",
    "npm/report-ui/**",
    "npm/ui/**",
    "npm/ui-kit/**",
    "scripts/check-embedded-assets.sh",
    "scripts/embedded-sources.mjs",
]

ACCEPTANCE = RUST + EMBEDDED_UI + [
    "examples/**",
    "extensions/**",
    "experiments/browser-sign-in/**",
    "experiments/evidence-contract/operation.py",
    "experiments/tool-panels/**",
    "packages/file-size/**",  # examples/package-registries publishes it
    "scripts/*acceptance*",
    "scripts/ci-tools.sh",
    "scripts/fixtures/**",
    "scripts/github-emulate/**",
    "scripts/playwright-ci/**",
    "scripts/ui-a11.cjs",
]

JOBS = {
    "crates-archives": RUST + EMBEDDED_UI + ["scripts/check-crates-release.py"],
    "otel-testbed": [Crates("seikika-cli", "seikika-connector-gitlab")]
    + EMBEDDED_UI
    + ["experiments/otel-testbed/**"],
    "connector-sdk-runtime-floors": ["extensions/connectors/python/**", "extensions/connectors/node/**"],
    "go-sdk": ["extensions/connectors/go/**", "extensions/connectors/tests/**"],
    "github-connector": [Crates("seikika-connector-github")]
    + ["scripts/github-emulate/**", "experiments/backstage-templates/**"],
    "acceptance": ACCEPTANCE,
    "acceptance-examples": ACCEPTANCE,
    "gitlab-acceptance": [
        Crates(
            "seikika-cli",
            "seikika-connector-gitlab",
            "seikika-connector-github",
            "seikika-connector-assessments",
            "seikika-connector-federation",
            "seikika-connector-runner",
            "seikika-facts",
        )
    ]
    + EMBEDDED_UI
    + [
        "examples/**",
        "scripts/gitlab/**",
        "scripts/template-places/**",
        "scripts/github-emulate/messages.mjs",
        "scripts/github-emulate/package*.json",
        "scripts/gitlab-acceptance.sh",
        "npm/report-ui/scripts/gitlab-federal-adoption.mjs",
        "npm/report-ui/scripts/chromium.mjs",
    ],
    # The pilot copies the starter portal and README.md, and builds seikika from this checkout.
    "report-action": RUST
    + EMBEDDED_UI
    + [
        "actions/**",
        "examples/repo-portal-starter/**",
        "README.md",
        "scripts/test-action-install.sh",
    ],
    "release-build": [Crates("seikika-cli", dev=True)] + EMBEDDED_UI + [
        "scripts/check-cli-size.sh", "benchmark/sql-packaging.mts", "CHANGELOG.md",
        "benchmark/cli-distributions.mts", "benchmark/cli-distributions.json",
        "examples/reference-portal/**", "examples/sql-standards/**",
    ],
    "scale-gate": [Crates("seikika-derive", dev=True), "scripts/scale-gate.py"],
    "reference-portal": ["examples/reference-portal/**", "scripts/ci-tools.sh"],
    # check:coupling reads the Cargo metadata and crate sources as well as the npm packages.
    "ui": NPM
    + RUST
    + [
        ".seikika/assessment-pr.json",
        "examples/catalog-ui-extensions/package*.json",
        "examples/catalog-ui-extensions/performance/package*.json",
        "examples/cloudflare-containers/package*.json",
        "experiments/federation-load/browser-tools/package*.json",
        "openclausespec/independent/package*.json",
        "scripts/github-emulate/package*.json",
        "scripts/playwright-ci/package*.json",
        "extensions/connectors/node/package.json",
        "scripts/assessment-pr.py",
        ".agents/skills/design-audit/scripts/**",
        "scripts/check-browser-waits*",
        "scripts/check-coupling*",
        "scripts/check-ui-packages.mjs",
        "scripts/design-audit-capture.test.mjs",
        "scripts/lint-language-files.mjs",
        "eslint.config.mjs",
        "eslint-suppressions.json",
    ],
    # Windows and macOS runners: build-embedded-ui (a local action, followed below) and what it builds.
    "embedded-ui-portability": EMBEDDED_UI,
    "typescript-builder": ["experiments/typescript-builder/**"],
    "pinned-release": [
        ".github/workflows/release-retrospectives.yml",
        ".seikika/release-retrospectives/**",
        "actions/setup/**",
        "packages/release-retrospective/**",
    ],
}

# The assessment checks the `ui` job records evidence for (its `assessments:check --only` list).
UI_ASSESSMENT_CHECKS = {"report-states", "module-coupling"}

PACKAGE_INCLUDE = re.compile(r"package:\s*[\"']?(\.\.?/[^\s\"',}\]]+)")
JOB_KEY = re.compile(r"^  ([A-Za-z0-9_-]+):")
LOCAL_ACTION = re.compile(r"uses:\s*\./((?:\.github/)?actions/[A-Za-z0-9_-]+)")
MISE_RUN = re.compile(r"mise run ([A-Za-z0-9_:.-]+)")


def trigger_paths(text):
    """The `on.pull_request.paths` list of a workflow, written one `- path` per line."""
    lines, paths, state = text.splitlines(), [], None
    for line in lines:
        if state is None and line == "  pull_request:":
            state = "event"
        elif state == "event" and line == "    paths:":
            state = "paths"
        elif state == "event" and not line.startswith("    "):
            break
        elif state == "paths":
            item = re.fullmatch(r"      - (\S+)", line)
            if not item:
                break
            paths.append(item.group(1).strip("\"'"))
    if not paths:
        raise SystemExit("ci-changes: the workflow lists no pull_request paths")
    return paths


def matches(path, pattern):
    """A `dir/**` pattern matches everything under dir; any other is an fnmatch glob."""
    if pattern.endswith("/**"):
        return path.startswith(pattern[:-2])
    return fnmatchcase(path, pattern)


def includes(root, patterns):
    """The package directories that the portals under `patterns` include, followed transitively."""
    queue = [root / p[:-3] for p in patterns if p.endswith("/**")]
    found, seen = set(), set()
    while queue:
        directory = queue.pop()
        if directory in seen or not directory.is_dir():
            continue
        seen.add(directory)
        for manifest in sorted(directory.rglob("*.yaml")):
            if "node_modules" in manifest.parts:
                continue
            for target in PACKAGE_INCLUDE.findall(manifest.read_text(errors="replace")):
                package = (manifest.parent / target).resolve()
                try:
                    relative = package.relative_to(root.resolve()).as_posix()
                except ValueError:
                    continue
                if relative.startswith("packages/") and relative not in found:
                    found.add(relative)
                    queue.append(package)
    return sorted(found)


def assessment_routes(root):
    """Path patterns of the PR assessment routes whose checks the `ui` job runs."""
    policy = json.loads((root / ".seikika/assessment-pr.json").read_text())
    patterns = []
    for route in policy.get("routes", []):
        if UI_ASSESSMENT_CHECKS & set(route.get("checks", [])):
            # The planner's `dir/*` covers the whole directory.
            patterns += [
                p + "*" if p.endswith("/*") else p for p in route.get("paths", [])
            ]
    return patterns


def job_blocks(text):
    """ci.yml split into its header (everything before the jobs) and one text block per job."""
    lines = text.splitlines()
    start = next((i for i, line in enumerate(lines) if line == "jobs:"), len(lines))
    blocks, name = {}, None
    for line in lines[start + 1 :]:
        key = JOB_KEY.match(line)
        if key:
            name = key.group(1)
            blocks[name] = []
        if name:
            blocks[name].append(line)
    return "\n".join(lines[:start]), {
        name: "\n".join(body) for name, body in blocks.items()
    }


def action_closure(root, text):
    """The local actions a job block uses, with the local actions those use."""
    found, queue = set(), LOCAL_ACTION.findall(text)
    while queue:
        action = queue.pop()
        if action in found:
            continue
        found.add(action)
        for name in ("action.yml", "action.yaml"):
            definition = root / action / name
            if definition.is_file():
                queue += LOCAL_ACTION.findall(definition.read_text())
    return found


def task_closure(tasks, names):
    """The mise tasks `names` run, with their dependencies and the tasks their commands run."""
    found, queue = set(), list(names)
    while queue:
        name = queue.pop()
        if name in found or name not in tasks:
            continue
        found.add(name)
        task = tasks[name]
        if not isinstance(task, dict):
            continue
        for key in ("depends", "depends_post", "wait_for"):
            value = task.get(key) or []
            queue += (
                [value]
                if isinstance(value, str)
                else [v for v in value if isinstance(v, str)]
            )
        run = task.get("run") or []
        queue += MISE_RUN.findall(
            run if isinstance(run, str) else "\n".join(map(str, run))
        )
    return found


class Repository:
    """The repository at HEAD, and the merge-base versions of the files compared section by section."""

    def __init__(self, root=ROOT, base_files=None, head_files=None, jobs=None):
        self.root = root
        self.jobs = JOBS if jobs is None else jobs
        # Each maps a path to its text: at the merge base (None: unknown), and at HEAD
        # (None: read the checkout).
        self.base_files = base_files
        self.head_files = head_files

    def head(self, path):
        if self.head_files is not None:
            return self.head_files(path)
        return (self.root / path).read_text()

    def base(self, path):
        if self.base_files is None:
            return None
        return self.base_files(path)

    def job_inputs(self):
        """Each gated job's input patterns, with the packages its examples include."""
        jobs = {}
        for job, entries in self.jobs.items():
            patterns = []
            for entry in entries:
                patterns += (
                    entry.patterns(self.root) if isinstance(entry, Crates) else [entry]
                )
            packages = includes(
                self.root, [p for p in patterns if p.startswith("examples/")]
            )
            jobs[job] = patterns + [f"{p}/**" for p in packages]
        if "ui" in jobs:
            jobs["ui"] = jobs["ui"] + assessment_routes(self.root)
        return jobs

    def ci_changes(self, jobs):
        """Jobs whose ci.yml block changed, or every job when the file's shared parts changed."""
        before = self.base(CI)
        if before is None:
            return set(jobs), f"{CI} (no base to compare)"
        head_header, head_blocks = job_blocks(self.head(CI))
        base_header, base_blocks = job_blocks(before)
        if head_header != base_header:
            return set(jobs), f"{CI} (its triggers, permissions or concurrency)"
        if head_blocks.keys() != base_blocks.keys():
            return set(jobs), f"{CI} (a job added or removed)"
        changed = {
            name for name in head_blocks if head_blocks[name] != base_blocks[name]
        }
        if changed & CONTROL_JOBS:
            return set(jobs), f"{CI} (job {sorted(changed & CONTROL_JOBS)[0]})"
        return changed & set(jobs), f"{CI} (the job's own block)"

    def mise_changes(self, jobs, blocks):
        """Jobs that run a changed mise task, or every job when mise.toml changed outside [tasks]."""
        before = self.base("mise.toml")
        if before is None:
            return set(jobs), "mise.toml (no base to compare)"
        try:
            base = tomllib.loads(before)
        except tomllib.TOMLDecodeError:
            # A base that mise can't parse either (a duplicate task key, #512) is no base to
            # compare: run every job, so the change that repairs it is fully checked.
            return set(jobs), "mise.toml (the base does not parse)"
        head = tomllib.loads(self.head("mise.toml"))
        head_tasks, base_tasks = head.pop("tasks", {}), base.pop("tasks", {})
        if head != base:
            return set(jobs), "mise.toml (outside [tasks])"
        changed = {
            t
            for t in head_tasks.keys() | base_tasks.keys()
            if head_tasks.get(t) != base_tasks.get(t)
        }
        selected = set()
        for job in jobs:
            text = blocks.get(job, "")
            for action in action_closure(self.root, text):
                for name in ("action.yml", "action.yaml"):
                    if (self.root / action / name).is_file():
                        text += "\n" + (self.root / action / name).read_text()
            uses = set(MISE_RUN.findall(text))
            # A removed task is not in HEAD's table; its name in the job's block still counts.
            if (task_closure(head_tasks, uses) | uses) & changed:
                selected.add(job)
        return selected, "mise.toml (a task the job runs)"

    def select_workflow(self, paths, workflow):
        """The reason a pull_request-paths workflow should run for these paths, or None."""
        text = self.head(workflow)
        patterns = trigger_paths(text)
        for path in paths:
            if any(matches(path, p) for p in EVERY_JOB):
                return path
            if path == "mise.toml" and "mise.toml" in patterns:
                selected, why = self.mise_changes(["workflow"], {"workflow": text})
                if selected:
                    return why
            elif any(matches(path, p) for p in patterns):
                return path
        return None

    def select(self, paths):
        """Map each gated job to the reason it runs, or None."""
        jobs = self.job_inputs()
        if any(any(matches(path, p) for p in EVERY_JOB) for path in paths):
            first = next(
                path for path in paths if any(matches(path, p) for p in EVERY_JOB)
            )
            return {job: first for job in jobs}
        reasons = {job: None for job in jobs}
        _, blocks = job_blocks(self.head(CI))
        for path in paths:
            if path == CI:
                selected, why = self.ci_changes(jobs)
            elif path == "mise.toml":
                selected, why = self.mise_changes(jobs, blocks)
            else:
                selected, why = set(), path
                for job, patterns in jobs.items():
                    actions = action_closure(self.root, blocks.get(job, ""))
                    if any(matches(path, p) for p in patterns) or any(
                        path.startswith(a + "/") for a in actions
                    ):
                        selected.add(job)
            for job in selected:
                reasons[job] = reasons[job] or why
        return reasons


def git(*args):
    return subprocess.run(
        ["git", *args], cwd=ROOT, capture_output=True, text=True, check=True
    ).stdout


def at_revision(revision):
    def read(path):
        try:
            return git("show", f"{revision}:{path}")
        except subprocess.CalledProcessError:
            return ""  # the file is new: every section of it counts as changed

    return read


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument(
        "--base", help="compare HEAD with its merge base with this revision"
    )
    source.add_argument(
        "--paths", help="read changed paths, one per line, from this file (- for stdin)"
    )
    source.add_argument("--all", action="store_true", help="select every job")
    parser.add_argument(
        "--explain", action="store_true", help="give the reason for each job on stderr"
    )
    parser.add_argument(
        "--workflow",
        metavar="FILE",
        help="print run=true|false for this pull_request-paths workflow instead",
    )
    args = parser.parse_args(argv)

    if args.all:
        reasons = {job: "--all" for job in JOBS}
        if args.workflow:
            reasons = {"run": "--all"}
    else:
        try:
            if args.base:
                merge_base = git("merge-base", args.base, "HEAD").strip()
                paths = git(
                    "diff", "--name-only", "--no-renames", merge_base, "HEAD"
                ).splitlines()
                repository = Repository(base_files=at_revision(merge_base))
            else:
                text = (
                    sys.stdin.read()
                    if args.paths == "-"
                    else Path(args.paths).read_text()
                )
                paths = [line.strip() for line in text.splitlines() if line.strip()]
                repository = Repository()
        except (OSError, subprocess.CalledProcessError) as error:
            detail = getattr(error, "stderr", None) or error
            print(
                f"ci-changes: cannot list the changed files: {str(detail).strip()}",
                file=sys.stderr,
            )
            return 2
        paths = [p for p in paths if p]
        if args.workflow:
            reasons = {"run": repository.select_workflow(paths, args.workflow)}
        else:
            reasons = repository.select(paths)
    for job, reason in reasons.items():
        print(f"{job}={'true' if reason else 'false'}")
        if args.explain:
            print(f"{job}: {reason or 'no input changed'}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
