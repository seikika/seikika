#!/usr/bin/env python3
"""Print one NDJSON record per task, and one per task runner, through Seikika's NDJSON slot.

The tasks come from each runner's own listing: `mise tasks ls --json`, `just --dump
--dump-format json`, `task --list-all --json` and the root `package.json` scripts. The adapter
reads a config file only where that listing leaves something out (docs/design/
task-runner-standards.md §2). It also reads the repository's GitHub Actions workflows and agent
instruction files for the commands that call tasks, or bypass them.

Usage: list-tasks.py [ROOT] [--stage LAYER:STAGE ...] [--stages JSON-LIST]
       list-tasks.py [ROOT] --check

--check lists what the listing would need and cannot find: a runner's program on PATH, or PyYAML
for a Taskfile or workflows. It prints one line each and exits 1, or exits 0 with no output.
`seikika doctor` runs it, so a missing prerequisite shows before a report (#489).
"""

import argparse
import importlib.util
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import sys
import tomllib

MISE_CONFIGS = ("mise.toml", ".mise.toml", ".config/mise.toml", "mise/config.toml")
JUSTFILES = ("justfile", "Justfile", ".justfile")
TASKFILES = ("Taskfile.yml", "Taskfile.yaml", "taskfile.yml", "taskfile.yaml")
AGENT_DOCS = ("AGENTS.md", "CLAUDE.md", "GEMINI.md", ".github/copilot-instructions.md")
# mise subcommands and their aliases: `mise <word>` with one of these is not a task shorthand.
MISE_SUBCOMMANDS = frozenset(
    "activate alias asdf backends bin-paths cache completion config current deactivate doctor "
    "en env exec fmt generate global hook-env hook-not-found implode install install-into latest "
    "link lock ls ls-remote mcp outdated plugins prune registry reshim run search self-update set "
    "settings shell sync tasks test-tool tool tool-stub trust uninstall unset unuse upgrade use "
    "version watch where which x r i u w g p".split()
)
# Seikika subcommands that serve each stage (docs/design/task-runner-standards.md §5.1).
STAGE_COMMANDS = {
    "operator:author": {"validate"},
    "operator:validate": {"validate"},
    "operator:test": {"test"},
    "operator:build-connector": {"doctor", "tools", "connector", "install", "push"},
    "operator:plan": {"plan"},
    "operator:deploy": {"serve"},
    "operator:monitor": {"report", "assess", "refresh", "score", "scorecard"},
    "package-author:author": {"validate"},
    "package-author:build-connector": {"connector", "install"},
    "package-author:test": {"test", "validate", "connector"},
    "user:discover": {"search", "get", "owner", "mcp", "query"},
    "user:build": {"query", "get"},
    "user:test": {"get", "query"},
    "user:deploy": {"token"},
}
CHECK_TOOLS = frozenset(
    "yamark bats shfmt shellcheck actionlint zizmor ruff fga gofmt golangci-lint "
    "pytest mypy eslint prettier biome tsc vue-tsc".split()
)
CARGO_CHECKS = frozenset("test clippy fmt nextest deny audit doc".split())
PACKAGE_MANAGER_SETUP = frozenset(
    "install i ci add exec pack publish dlx view config store setup env -v --version".split()
)
SEIKIKA_SETUP = frozenset("install serve token push init vendor".split())
SHELL_KEYWORDS = ("if ", "then ", "else ", "elif ", "do ", "while ", "until ", "! ")
SKIP_WORDS = frozenset("fi done esac then else do { } ( ) export set local declare".split())
TEMPLATE = re.compile(r"\{\{.*?\}\}")
POSITIONAL = re.compile(r"\$(?:[1-9@*]|\{[1-9@*])")
SHELL_SYNTAX = (
    ("command-substitution", re.compile(r"\$\(|`")),
    ("variable", re.compile(r"\$\{?[A-Za-z_]")),
    ("env-prefix", re.compile(r"^\s*[A-Za-z_][A-Za-z0-9_]*=\S*\s")),
    ("single-quote", re.compile(r"(?:^|\s)'")),
    ("semicolon", re.compile(r";")),
    ("glob", re.compile(r"(?:^|\s)[^\s'\"=-]*[*?][^\s'\"]*")),
    ("tilde", re.compile(r"(?:^|\s)~/")),
    ("process-substitution", re.compile(r"[<>]\(")),
)
SEPARATORS = re.compile(r"&&|\|\||;|\n|\|")


def run(argv, cwd, ok=(0,)):
    """Run a runner's own listing command; return (exit code, stdout)."""
    env = dict(os.environ, MISE_OFFLINE="1", NO_COLOR="1")
    try:
        result = subprocess.run(argv, cwd=cwd, capture_output=True, text=True, env=env, check=False)
    except FileNotFoundError as error:
        raise SystemExit(f"{argv[0]} is not on PATH: {error}") from error
    if result.returncode not in ok:
        raise SystemExit(f"{shlex.join(argv)} exited {result.returncode}: {result.stderr.strip()}")
    return result.returncode, result.stdout


def load_yaml(path):
    try:
        import yaml  # only Taskfiles and workflows need PyYAML
    except ImportError as error:
        raise SystemExit(f"PyYAML is needed to read {path}: pip install pyyaml") from error
    return yaml.safe_load(path.read_text(encoding="utf-8")) or {}


def missing_prerequisites(root):
    """What the listing of `root` needs and cannot find, one line each."""
    runners = (("mise", MISE_CONFIGS), ("just", JUSTFILES), ("task", TASKFILES))
    missing = [
        f"{program} is not on PATH, and {found.name} needs it to list its tasks"
        for program, configs in runners
        for found in [next((root / c for c in configs if (root / c).is_file()), None)]
        if found is not None and shutil.which(program) is None
    ]
    yaml_files = [root / t for t in TASKFILES if (root / t).is_file()]
    yaml_files += sorted((root / ".github/workflows").glob("*.y*ml"))
    if yaml_files and importlib.util.find_spec("yaml") is None:
        where = yaml_files[0].relative_to(root)
        missing.append(f"PyYAML is not installed for {sys.executable}, and {where} needs it: pip install pyyaml")
    return missing


def tracked(root, *paths):
    out = subprocess.run(
        ["git", "ls-files", "--", *paths], cwd=root, capture_output=True, text=True, check=False,
    ).stdout
    return [line for line in out.splitlines() if line]


def ignored(root, path):
    return subprocess.run(
        ["git", "check-ignore", "-q", "--no-index", path], cwd=root, check=False,
    ).returncode == 0


# --- reading a command line ---------------------------------------------------------------


def segments(command):
    """The simple commands in a body: split on &&, ||, ;, | and newlines, but not inside a
    runner's template, such as mise's `{{usage.out | quote}}`."""
    templates = iter(TEMPLATE.findall(command))
    parts = SEPARATORS.split(TEMPLATE.sub("\0", command))
    return [re.sub("\0", lambda _: next(templates), part.strip()) for part in parts if part.strip()]


def words(segment):
    try:
        return shlex.split(segment, comments=True)
    except ValueError:
        return segment.split()


def program(segment):
    parts = [w for w in words(segment) if not re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", w)]
    if not parts:
        return ""
    return re.sub(r"^\./", "", parts[0])


def shell_syntax(command):
    text = TEMPLATE.sub("X", command)
    return sorted({name for name, pattern in SHELL_SYNTAX if pattern.search(text)})


def needs_sh(commands):
    for command in commands:
        for segment in segments(TEMPLATE.sub("X", command)):
            prog = program(segment)
            first = words(segment)[1:2]
            if prog.endswith(".sh") or (prog in ("bash", "sh") and first):
                return True
    return False


def seikika_call(commands):
    for command in commands:
        for segment in segments(command):
            parts = words(TEMPLATE.sub("X", segment))
            if parts and Path(parts[0]).name in ("seikika", "seikika.exe") and len(parts) > 1:
                return parts[1]
    return ""


def stages_of(tags):
    return sorted(tag.split(":", 1)[1] for tag in tags if tag.startswith("seikika:") and tag.count(":") == 2)


def stage_mismatch(stages, subcommand):
    if not subcommand:
        return False
    expected = [STAGE_COMMANDS[s] for s in stages if s in STAGE_COMMANDS]
    return bool(expected) and not any(subcommand in allowed for allowed in expected)


def task_record(runner, name, *, description, hidden, depends, commands, sources=(), outputs=(),
                args=(), confirm=False, windows, tags=(), deprecated=(), unstable=(), file="",
                command):
    stages = stages_of(tags)
    grouped = name.replace("/", ":") if runner == "mise" and name.startswith("//") else name
    subcommand = seikika_call(commands)
    syntax = sorted({s for c in commands for s in shell_syntax(c)})
    return {
        "type": "record",
        "kind": "task",
        "externalId": f"task:{runner}:{name}",
        "data": {
            "runner": runner,
            "name": name,
            "nameParts": [p for p in re.split(r"::|:", grouped) if p],
            "description": description or "",
            "hidden": bool(hidden),
            "depends": list(depends),
            "commands": [c for c in commands for c in segments(c)],
            "programs": sorted({program(s) for c in commands for s in segments(c)} - {""}),
            "sources": list(sources),
            "outputs": list(outputs),
            "args": list(args),
            "rawArgs": any(POSITIONAL.search(TEMPLATE.sub("X", c)) for c in commands),
            "confirm": bool(confirm),
            "windows": windows,
            "shellSyntax": syntax,
            "tags": list(tags),
            "stages": stages,
            "seikika": subcommand,
            "stageMismatch": stage_mismatch(stages, subcommand),
            "deprecated": list(deprecated),
            "unstable": list(unstable),
            "file": file,
            "command": command,
        },
    }


def portable(commands, shell_ok=True):
    if not shell_ok or needs_sh(commands):
        return "needs-sh"
    return "portable" if not any(shell_syntax(c) for c in commands) else "needs-sh"


# --- the runners ---------------------------------------------------------------------------


def mise_dependency(project, dep):
    """Bare task references in a mise project resolve within that project."""
    if not isinstance(dep, str) or dep.startswith(("./", "../")):
        return dep
    if dep.startswith("//"):
        return dep.removeprefix("//:")
    return f"{project}:{dep.lstrip(':')}" if project else dep


def mise_tasks(root):
    config = next((root / c for c in MISE_CONFIGS if (root / c).is_file()), None)
    if config is None:
        return None
    settings = tomllib.loads(config.read_text(encoding="utf-8"))
    listing = ["mise", "tasks", "ls", "--json", "--hidden"]
    if settings.get("monorepo_root"):
        listing.append("--all")
    _, out = run(listing, root)
    listed = [t for t in json.loads(out or "[]") if not t.get("global")]
    listed = [t for t in listed if _inside(root, t.get("source") or "")]
    toml = {}
    for source in {t["source"] for t in listed if str(t.get("source", "")).endswith(".toml")}:
        toml[source] = tomllib.loads(Path(source).read_text(encoding="utf-8")).get("tasks", {})
    records = []
    for task in listed:
        # Keep root IDs stable. A child task //project:test and a root task
        # named project:test are distinct, even though mise accepts short names.
        name = task["name"].removeprefix("//:")
        project, local = name.split(":", 1) if name.startswith("//") else ("", name)
        raw = toml.get(task.get("source"), {}).get(local, {})
        raw = raw if isinstance(raw, dict) else {}
        steps = task.get("run") or []
        commands = [s for s in steps if isinstance(s, str)]
        refs = [s.get("task") or s.get("tasks") for s in steps if isinstance(s, dict)]
        deps = [*task.get("depends", []), *task.get("depends_post", []), *_flat(refs)]
        file = task.get("file") or ""
        if "run_windows" in raw:
            windows = "variant"
        elif file:
            windows = _file_task_windows(Path(file))
        else:
            windows = portable(commands)
        deprecated = []
        if raw.get("output") == "quiet":
            deprecated.append('output = "quiet"')
        if any(re.search(r"\{\{\s*(arg|option|flag)\(", c) for c in commands):
            deprecated.append("Tera arg()/option()/flag()")
        cache = task.get("cache") or {}
        unstable = [k for k in ("secrets", "daemons") if task.get(k)]
        if isinstance(cache, dict) and cache.get("enabled"):
            unstable.append("cache")
        records.append(task_record(
            "mise", name,
            description=task.get("description"),
            hidden=task.get("hide"),
            depends=[mise_dependency(project, dep) for dep in deps],
            commands=commands,
            sources=task.get("sources") or [],
            outputs=task["outputs"] if isinstance(task.get("outputs"), list) else [],
            args=re.findall(r'(?:arg|flag)\s+"([^"]+)"', task.get("usage") or ""),
            confirm=bool(raw.get("confirm")),
            windows=windows,
            tags=task.get("tags") or [],
            deprecated=deprecated,
            unstable=unstable,
            file=_rel(root, file or task.get("source") or ""),
            command=f"mise tasks info {shlex.quote(task['name'])} --json",
        ))
    code, out = run(["mise", "tasks", "validate", "--json"], root, ok=(0, 1))
    issues = json.loads(out or "{}").get("issues", []) if out.strip() else []
    errors = sum(1 for i in issues if i.get("severity") == "error") or (1 if code else 0)
    runner = {
        "path": _rel(root, str(config)),
        "minVersion": str(settings.get("min_version", "")),
        "validateErrors": errors,
        "hasFormatter": False,
        "formatted": True,
        "locked": bool(tracked(root, "mise.lock")),
        "deprecated": ["experimental_monorepo_root"] if settings.get("experimental_monorepo_root") else [],
        "unstable": [],
        "caches": [],
        "command": shlex.join(listing),
    }
    return records, runner


def _file_task_windows(path):
    if path.suffix.lower() in (".ps1", ".cmd", ".bat", ".exe"):
        return "portable"
    if path.with_suffix(".ps1").exists():
        return "variant"
    first = path.read_text(encoding="utf-8", errors="replace").splitlines()[:1]
    shebang = first[0] if first else ""
    return "portable" if re.search(r"python|node|deno|bun|pwsh", shebang) else "needs-sh"


def just_tasks(root):
    justfile = next((root / j for j in JUSTFILES if (root / j).is_file()), None)
    if justfile is None:
        return None
    _, out = run(["just", "--dump", "--dump-format", "json"], root)
    dump = json.loads(out)
    text = justfile.read_text(encoding="utf-8")
    settings = dump.get("settings", {})
    windows_shell = bool(
        re.search(r"^\s*\[windows\]\s*\n\s*set\s+shell\b", text, re.M)
        or settings.get("windows_shell") or settings.get("windows_powershell")
    )
    deprecated = [k.replace("_", "-") for k in ("windows_shell", "windows_powershell") if settings.get(k)]
    records = []
    for recipe in _just_recipes(dump):
        attrs = recipe.get("attributes", [])
        flat = {a if isinstance(a, str) else next(iter(a)) for a in attrs}
        tags = [v for a in attrs if isinstance(a, dict) for k, vs in a.items()
                if k in ("group", "metadata") for v in (vs if isinstance(vs, list) else [vs])]
        lines = ["".join(_just_fragment(f) for f in line) for line in recipe.get("body", [])]
        lines = [line.lstrip("@-") for line in lines if line.strip()]
        shebang = recipe.get("shebang") or (lines and lines[0].startswith("#!"))
        if shebang:
            commands, windows = [lines[0]], "needs-sh"
        else:
            commands, windows = lines, portable(lines, shell_ok=windows_shell)
        records.append(task_record(
            "just", recipe["namepath"],
            description=recipe.get("doc"),
            hidden=recipe.get("private"),
            depends=[d["recipe"] for d in recipe.get("dependencies", [])],
            commands=commands,
            args=[p["name"] for p in recipe.get("parameters", [])],
            confirm="confirm" in flat,
            windows=windows,
            tags=tags,
            unstable=["[cache]"] if "cache" in flat else [],
            file=_rel(root, str(justfile)),
            command="just --dump --dump-format json",
        ))
    fmt = subprocess.run(["just", "--fmt", "--check"], cwd=root, capture_output=True, check=False)
    version = re.search(r"^\s*set\s+minimum-version\s*:=\s*['\"]([^'\"]+)", text, re.M)
    runner = {
        "path": _rel(root, str(justfile)),
        "minVersion": version.group(1) if version else "",
        "validateErrors": len(dump.get("warnings", [])),
        "hasFormatter": True,
        "formatted": fmt.returncode == 0,
        "locked": True,
        "deprecated": deprecated,
        "unstable": ["set unstable"] if settings.get("unstable") else [],
        "caches": [".justcache/"] if any(r["data"]["unstable"] for r in records) else [],
        "command": "just --dump --dump-format json",
    }
    return records, runner


def _just_recipes(dump):
    yield from dump.get("recipes", {}).values()
    for module in dump.get("modules", {}).values():
        yield from _just_recipes(module)


def _just_fragment(fragment):
    return fragment if isinstance(fragment, str) else "{{X}}"


def go_task_tasks(root):
    taskfile = next((root / t for t in TASKFILES if (root / t).is_file()), None)
    if taskfile is None:
        return None
    code, out = run(["task", "--list-all", "--json"], root, ok=tuple(range(256)))
    if code:
        listed, errors = [], 1
    else:
        listed, errors = json.loads(out).get("tasks", []), 0
    files = {}
    records = []
    for task in listed:
        location = Path(task.get("location", {}).get("taskfile") or taskfile)
        files.setdefault(location, (load_yaml(location).get("tasks") or {}))
        body = _task_body(files[location], task["name"])
        cmds = body.get("cmds") or ([body["cmd"]] if "cmd" in body else [])
        commands = [c if isinstance(c, str) else c.get("cmd", "") for c in cmds
                    if isinstance(c, str) or "cmd" in c]
        refs = [c["task"] for c in cmds if isinstance(c, dict) and "task" in c]
        platforms = body.get("platforms") or []
        if platforms and not any(p.startswith("windows") for p in platforms):
            windows = "skipped"
        else:
            windows = "needs-sh" if needs_sh(commands) else "portable"
        deps = [d if isinstance(d, str) else d.get("task", "") for d in body.get("deps") or []]
        requires = (body.get("requires") or {}).get("vars") or []
        records.append(task_record(
            "task", task["name"],
            description=task.get("desc"),
            hidden=body.get("internal"),
            depends=[*deps, *refs],
            commands=commands,
            sources=body.get("sources") or [],
            outputs=body.get("generates") or [],
            args=[r if isinstance(r, str) else r.get("name", "") for r in requires],
            confirm=bool(body.get("prompt")),
            windows=windows,
            file=_rel(root, str(location)),
            command="task --list-all --json",
        ))
    doc = load_yaml(taskfile)
    caches = [".task/"] if any(r["data"]["sources"] for r in records) else []
    runner = {
        "path": _rel(root, str(taskfile)),
        "minVersion": str(doc.get("version", "")),
        "validateErrors": errors,
        "hasFormatter": False,
        "formatted": True,
        "locked": True,
        "deprecated": [],
        "unstable": [],
        "caches": [*caches, "Taskfile.override.yml"],
        "command": "task --list-all --json",
    }
    return records, runner


def _task_body(tasks, name):
    parts = name.split(":")
    for start in range(len(parts)):
        body = tasks.get(":".join(parts[start:]))
        if body is not None:
            return {"cmds": [body]} if isinstance(body, str) else ({"cmds": body} if isinstance(body, list) else body)
    return {}


def npm_tasks(root):
    manifest = root / "package.json"
    if not manifest.is_file():
        return None
    data = json.loads(manifest.read_text(encoding="utf-8"))
    scripts = data.get("scripts") or {}
    if not scripts:
        return None
    records = []
    for name, script in scripts.items():
        records.append(task_record(
            "npm", name,
            description="",
            hidden=False,
            depends=_npm_calls(script, scripts),
            commands=[script],
            windows=portable([script]),
            file="package.json",
            command=f"npm pkg get scripts.{name}",
        ))
    runner = {
        "path": "package.json",
        "minVersion": str(data.get("packageManager", "")),
        "validateErrors": 0,
        "hasFormatter": False,
        "formatted": True,
        "locked": True,
        "deprecated": [],
        "unstable": [],
        "caches": [],
        "command": "npm pkg get scripts",
    }
    return records, runner


def _npm_calls(command, scripts):
    called = []
    for segment in segments(command):
        parts = words(segment)
        if not parts or parts[0] not in ("pnpm", "npm", "yarn", "bun"):
            continue
        rest = [p for p in parts[1:] if not p.startswith("-")]
        if rest[:1] == ["run"]:
            rest = rest[1:]
        if parts[0] == "pnpm" and "--filter" in parts:
            continue
        if rest and rest[0] in scripts:
            called.append(rest[0])
    return called


# --- the repository around the runners ----------------------------------------------------


def ci_commands(root):
    """(where, simple command) for every `run:` line that checks a pull request: in the workflows
    that pull requests trigger, and in the repository's own composite actions those workflows use.

    Left out, because no contributor runs them before pushing: release, scheduled and post-merge
    (`pull_request: {types: [closed]}`) workflows; jobs and steps whose `if:` requires another
    event; steps that run in a directory outside the checkout, such as a consumer repository the
    job sets up; commands run from a second checkout at another commit, whose tasks this one's
    runner cannot list; and lines inside a quoted argument, such as a script passed to a
    container."""
    found, used = [], []
    for path in sorted((root / ".github/workflows").glob("*.y*ml")):
        doc = load_yaml(path)
        if not _on_pull_request(doc):
            continue
        for job_name, job in (doc.get("jobs") or {}).items():
            job = job or {}
            if not _runs_on_pull_requests(job.get("if")):
                continue
            where = f"{_rel(root, str(path))}#{job_name}"
            found += _steps_commands(job.get("steps") or [], where, used, _default_directory(job))
    seen = set()
    while used:
        name = used.pop(0)
        if name in seen:
            continue
        seen.add(name)
        for path in sorted((root / ".github/actions" / name).glob("action.y*ml"))[:1]:
            steps = (load_yaml(path).get("runs") or {}).get("steps") or []
            found += _steps_commands(steps, f"{_rel(root, str(path))}#action", used)
    return [(where, s) for where, s in found if s]


def _steps_commands(steps, where, used, directory=None):
    checkouts = [
        str(step["with"]["path"]).removeprefix("./").rstrip("/")
        for step in steps
        if isinstance(step, dict) and str(step.get("uses", "")).startswith("actions/checkout@")
        and isinstance(step.get("with"), dict) and step["with"].get("path")
    ]
    found = []
    for step in steps:
        if not isinstance(step, dict):
            continue
        action = re.match(r"^\./\.github/actions/([^/@\s]+)", str(step.get("uses", "")))
        if action:
            used.append(action.group(1))
        script = step.get("run")
        if not isinstance(script, str) or not _runs_on_pull_requests(step.get("if")):
            continue
        if _outside_checkout(step.get("working-directory", directory)):
            continue
        for line in _command_lines(script):
            for segment in segments(line):
                command = _strip_keywords(segment)
                if command and not _from_checkout(command, checkouts):
                    found.append((where, command))
    return found


def _default_directory(job):
    defaults = (job.get("defaults") or {}).get("run") or {}
    return defaults.get("working-directory")


def _on_pull_request(doc):
    """Whether pull requests trigger a workflow, before they merge (composite actions have no
    triggers and are scanned through the workflows that use them)."""
    # PyYAML reads the `on:` key as the boolean True (YAML 1.1).
    triggers = doc.get("on", doc.get(True)) or {}
    if isinstance(triggers, str):
        triggers = [triggers]
    if "pull_request" not in triggers:
        return False
    spec = triggers.get("pull_request") if isinstance(triggers, dict) else None
    types = spec.get("types") if isinstance(spec, dict) else None
    return not types or any(t != "closed" for t in types)


EVENT_TEST = re.compile(r"github\.event_name\s*(==|!=)\s*'([a-z_]+)'")
# A workflow_call or workflow_dispatch input given a value; a pull request sets no inputs.
INPUT_SET = re.compile(r"\binputs\.[A-Za-z0-9_-]+\s*!=\s*''")


def _runs_on_pull_requests(condition):
    """False for an `if:` that requires another event: a conjunction (no `||`) that tests
    github.event_name equal to something else or not equal to pull_request, or that requires an
    input to be set, which only a workflow_call or workflow_dispatch event does."""
    if not isinstance(condition, str) or "||" in condition:
        return True
    if INPUT_SET.search(condition):
        return False
    return not any((op == "==") != (event == "pull_request") for op, event in EVENT_TEST.findall(condition))


def _outside_checkout(directory):
    """A working directory given by an expression that is not under the workspace, such as
    ${{ runner.temp }}/pilot, holds another repository, not this checkout."""
    text = str(directory or "").strip()
    return text.startswith("${{") and "github.workspace" not in text


def _from_checkout(command, checkouts):
    """Whether a command runs a script from a second checkout (actions/checkout `with: path`)."""
    parts = words(command)[:2]
    return any(part.removeprefix("./").startswith(path + "/") for part in parts for path in checkouts)


# `<<WORD` or `<<-'WORD'` where a command could redirect: not `$((1<<x))`, and not a here-string.
HEREDOC = re.compile(r"(?:^|(?<=[\s;&|]))<<(?!<)-?\s*(['\"]?)([A-Za-z_][A-Za-z0-9_]*)\1")


def _command_lines(script):
    """The lines of a `run:` script that start outside a quoted string or a heredoc body, with
    continuations joined. A quote or heredoc still open at the end of the script was misread, so
    then every line counts."""
    all_lines = script.replace("\\\n", " ").splitlines()
    lines, quote, heredoc = [], None, None
    for line in all_lines:
        if heredoc is not None:
            if line.strip() == heredoc:
                heredoc = None
            continue
        starts_outside = quote is None
        quote, outside = _scan(line, quote)
        if starts_outside:
            lines.append(line)
            found = next((m for m in HEREDOC.finditer(line) if m.start() in outside), None)
            heredoc = found.group(2) if found else None
    return all_lines if quote is not None or heredoc is not None else lines


def _quote_after(line, quote):
    """The quote still open at the end of a shell line, given the one open at its start."""
    return _scan(line, quote)[0]


def _scan(line, quote):
    """(the quote open at the end of a shell line, the positions in it outside quotes and
    comments), given the quote open at its start."""
    escaped, previous, outside = False, " ", set()
    for i, char in enumerate(line):
        if quote is None and not escaped:
            outside.add(i)
        if escaped:
            escaped = False
        elif char == "\\" and quote != "'":
            escaped = True
        elif quote is None and char == "#" and previous.isspace():
            outside.discard(i)
            break
        elif quote is None and char == "'" and previous == "$":
            quote = "$'"  # ANSI-C quoting, where a backslash escapes
        elif quote is None and char in "'\"":
            quote = char
        elif char == quote or (quote == "$'" and char == "'"):
            quote = None
        previous = char
    return quote, outside


def _strip_keywords(segment):
    """Drop shell keywords and leading VAR=value words; '' for a line that runs nothing."""
    text = segment.strip()
    changed = True
    while changed:
        changed = False
        for keyword in SHELL_KEYWORDS:
            if text.startswith(keyword):
                text, changed = text[len(keyword):].strip(), True
    first = text.split(" ", 1)[0] if text else ""
    if not text or first.startswith("#") or first in SKIP_WORDS or first in ("for", "case"):
        return ""
    return _after_assignments(text)


def _after_assignments(text):
    parts = text.split()
    while parts and re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", parts[0]):
        parts.pop(0)
    return " ".join(parts)


def is_check(segment):
    """Whether a CI command runs a check directly, rather than through a task or as setup."""
    parts = words(segment)
    if not parts:
        return False
    prog = Path(re.sub(r"^\./", "", parts[0])).name
    rest = [p for p in parts[1:] if not p.startswith("-")]
    sub = rest[0] if rest else ""
    if prog in ("mise", "just", "task"):
        return False
    if prog == "seikika":
        return sub not in SEIKIKA_SETUP and not (sub == "tools" and rest[1:2] == ["install"])
    if prog == "cargo":
        return sub in CARGO_CHECKS
    if prog in ("pnpm", "npm", "yarn"):
        flags_with_values = {"--filter", "--prefix", "-C", "--dir"}
        args, skip = [], False
        for part in parts[1:]:
            if skip:
                skip = False
            elif part in flags_with_values:
                skip = True
            elif not part.startswith("-"):
                args.append(part)
        return bool(args) and args[0] not in PACKAGE_MANAGER_SETUP and not (args[0] == "run" and not args[1:])
    if prog in ("python", "python3"):
        return "pip" not in parts[1:3] and "-c" not in parts[1:2] and len(parts) > 1
    if prog == "node":
        return len(parts) > 1
    if prog in ("bash", "sh"):
        return bool(sub) and (sub.endswith(".sh") or sub.startswith("scripts/"))
    if prog == "go":
        return sub in ("vet", "test")
    if re.search(r"install|setup|tools", prog):
        return False
    return prog in CHECK_TOOLS or prog.endswith(".sh")


# Where a command starts: a line, or after a shell separator.
COMMAND_START = r"(?:^|&&|\|\||[;|])\s*"


def command_spans(markdown):
    """The commands in a Markdown document: inline code and the lines of fenced blocks. Prose
    is left out, so "just a wrapper" or "each task runs" is not a task call."""
    spans, fenced = [], False
    for line in markdown.splitlines():
        if line.lstrip().startswith(("```", "~~~")):
            fenced = not fenced
        elif fenced:
            spans.append(line.strip())
        else:
            spans.extend(re.findall(r"`([^`\n]+)`", line))
    return spans


def task_refs(text, runner):
    """Task names after `mise run`, `just` or `task` in commands, one command per line."""
    if runner == "mise":
        pattern = r"\bmise\s+(?:run|r)\s+((?:-[\w-]+\s+)*)([A-Za-z0-9_./:-]+)"
    elif runner == "just":
        pattern = COMMAND_START + r"just\s+((?:-[\w-]+\s+)*)([A-Za-z0-9_-]+(?:::[A-Za-z0-9_-]+)*)"
    elif runner == "task":
        pattern = COMMAND_START + r"task\s+((?:-[\w-]+\s+)*)([A-Za-z0-9_.-]+(?::[A-Za-z0-9_.-]+)*)"
    else:
        return []
    return [m.group(2) for m in re.finditer(pattern, text, re.MULTILINE)]


def mise_shorthands(text, names):
    return sorted({m.group(1) for m in re.finditer(r"\bmise\s+([A-Za-z0-9_:-]+)", text)
                   if m.group(1) in names and m.group(1) not in MISE_SUBCOMMANDS})


def ci_pinned(root, runner, npm_pin):
    if runner == "npm":
        return bool(npm_pin)
    action = {"mise": ("jdx/mise-action", "version"), "just": ("extractions/setup-just", "just-version"),
              "task": ("go-task/setup-task", "version")}[runner]
    steps = []
    for path in list((root / ".github/workflows").glob("*.y*ml")) + list((root / ".github/actions").glob("*/action.y*ml")):
        doc = load_yaml(path)
        jobs = doc.get("jobs") or {"action": doc.get("runs") or {}}
        for job in jobs.values():
            for step in (job or {}).get("steps") or []:
                if isinstance(step, dict) and str(step.get("uses", "")).startswith(action[0] + "@"):
                    steps.append(step)
    return bool(steps) and all((s.get("with") or {}).get(action[1]) for s in steps)


def runner_record(root, runner, info, tasks, *, primary, stages, ci, docs, primary_tasks):
    names = {t["data"]["name"] for t in tasks}
    commands = "\n".join(command_spans(docs))
    refs = {r for _, line in ci for r in task_refs(line, runner)} | set(task_refs(commands, runner))
    if runner == "mise":
        # CLI calls can omit // for child tasks or explicitly address //:root.
        refs = {r.removeprefix("//:") for r in refs}
        names |= {n[2:] for n in names if n.startswith("//")}
    shorthand = mise_shorthands(docs + "\n".join(line for _, line in ci), names) if runner == "mise" else []
    covered = {s for t in tasks for s in t["data"]["stages"]}
    undelegated = []
    if not primary and runner == "npm":
        reached = {c for t in primary_tasks for cmd in t["data"]["commands"]
                   for c in _npm_calls(cmd, names)}
        calls_primary = {t["data"]["name"] for t in tasks
                         if any(p in ("mise", "just", "task") for p in t["data"]["programs"])}
        frontier = set(reached | calls_primary)
        by_name = {t["data"]["name"]: t for t in tasks}
        while frontier:
            name = frontier.pop()
            for dep in by_name.get(name, {"data": {"depends": []}})["data"]["depends"]:
                if dep not in reached:
                    reached.add(dep)
                    frontier.add(dep)
        lifecycle = re.compile(r"^(pre|post)?(install|prepare|prepublish|prepublishOnly|prepack|postpack|publish)$")
        undelegated = sorted(n for n in names if n not in reached | calls_primary and not lifecycle.match(n))
    return {
        "type": "record",
        "kind": "task-runner",
        "externalId": f"task-runner:{runner}:{info['path']}",
        "data": {
            "runner": runner,
            "path": info["path"],
            "primary": primary,
            "tasks": len(tasks),
            "undescribed": sum(1 for t in tasks if not t["data"]["description"]),
            "minVersion": info["minVersion"],
            "ciPinned": ci_pinned(root, runner, info["minVersion"]),
            "validateErrors": info["validateErrors"],
            "hasFormatter": info["hasFormatter"],
            "formatted": info["formatted"],
            "locked": info["locked"],
            "deprecated": info["deprecated"],
            "unstable": info["unstable"],
            "unignoredCaches": [c for c in info["caches"] if not ignored(root, c.rstrip("/") + ("/x" if c.endswith("/") else ""))],
            "inlineCiChecks": [f"{where}: {line}"[:200] for where, line in ci if is_check(line)] if primary else [],
            "danglingTaskRefs": sorted(refs - names),
            "shorthandCalls": shorthand,
            "undelegated": undelegated,
            "stagesWithoutTask": sorted(set(stages) - covered) if primary else [],
            "command": info["command"],
        },
    }


def _rel(root, path):
    if not path:
        return ""
    try:
        return Path(path).resolve().relative_to(root).as_posix()
    except ValueError:
        return Path(path).as_posix()


def _inside(root, path):
    try:
        Path(path).resolve().relative_to(root)
    except ValueError:
        return False
    return True


def _flat(items):
    for item in items:
        if isinstance(item, list):
            yield from item
        elif item:
            yield item


def collect(root, stages):
    root = root.resolve()
    found = []
    for runner, reader in (("mise", mise_tasks), ("just", just_tasks), ("task", go_task_tasks), ("npm", npm_tasks)):
        result = reader(root)
        if result and result[0]:
            found.append((runner, *result))
    ci = ci_commands(root) if (root / ".github").is_dir() else []
    docs = "\n".join(p.read_text(encoding="utf-8") for d in AGENT_DOCS
                     for p in [root / d] if p.is_file())
    records = []
    primary_tasks = found[0][1] if found else []
    for index, (runner, tasks, info) in enumerate(found):
        records.extend(tasks)
        records.append(runner_record(root, runner, info, tasks, primary=index == 0, stages=stages,
                                     ci=ci, docs=docs, primary_tasks=primary_tasks))
    return records


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("root", nargs="?", default=".", type=Path, help="the checkout to read")
    parser.add_argument("--stage", action="append", default=[], metavar="LAYER:STAGE",
                        help="an SDLC stage that must have a task tagged seikika:LAYER:STAGE")
    parser.add_argument("--stages", default="[]", metavar="JSON-LIST",
                        help='the same stages as one JSON list, as the package passes them: ["operator:validate"]')
    parser.add_argument("--check", action="store_true",
                        help="list missing prerequisites instead of tasks; exit 1 when there are any")
    args = parser.parse_args(argv)
    if args.check:
        missing = missing_prerequisites(args.root)
        for line in missing:
            print(line)
        return 1 if missing else 0
    try:
        stages = json.loads(args.stages)
    except json.JSONDecodeError as error:
        parser.error(f"--stages is not JSON: {error}")
    if not isinstance(stages, list) or not all(isinstance(s, str) for s in stages):
        parser.error("--stages must be a JSON list of LAYER:STAGE strings")
    for record in collect(args.root, args.stage + [s for s in stages if s not in args.stage]):
        print(json.dumps(record, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
