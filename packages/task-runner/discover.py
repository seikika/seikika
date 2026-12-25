"""Trace declared calls without launching a runner, a project script or an agent."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import shlex
import sys
import tomllib

HERE = Path(__file__).resolve().parent
TASKS = runpy.run_path(str(HERE / "list-tasks.py"))
FLAGS = {"-v", "--version", "--help", "-h"}
MANAGERS = {"pnpm", "yarn", "npm", "bun"}
CARGO_CONFIGS = (".cargo/config", ".cargo/config.toml")
# Cargo ignores aliases shadowed by built-in subcommands. Never invoke the
# inspected checkout's toolchain to ask which commands it provides.
CARGO_BUILTINS = frozenset("""
    add bench build check clean config doc fetch fix generate-lockfile git-checkout
    help info init install locate-project login logout metadata new owner package
    pkgid publish read-manifest remove report run rustc rustdoc search test tree
    uninstall update vendor verify-project version yank
""".split())


def local(root, name):
    path = root / name
    if not path.resolve().is_relative_to(root) or path.resolve() != path.absolute():
        raise ValueError(f"outside root or linked input: {name}")
    return path


def read(root, name):
    path = local(root, name)
    if not path.exists():
        return None
    if not path.is_file() or path.stat().st_size > 1048576:
        raise ValueError(f"unsupported input: {name}")
    return path.read_bytes()


def items(value):
    return value if isinstance(value, list) else [value]


def tasks(root):
    entries = {}
    package = read(root, "package.json")
    for name, command in json.loads(package or "{}").get("scripts", {}).items():
        entries["npm:" + name] = ("package.json", [], [command])
    configs = [f for f in ("mise.toml", ".mise.toml") if read(root, f) is not None]
    if len(configs) > 1:
        raise ValueError("multiple mise configurations require review")
    if configs:
        config = configs[0]
        for name, spec in tomllib.loads(read(root, config).decode()).get("tasks", {}).items():
            if not isinstance(spec, dict):
                spec = {"run": spec}
            deps = [d if isinstance(d, str) else None for d in items(spec.get("depends", []))]
            body = items(spec.get("run", []))
            if any(key in spec for key in ("dir", "file", "shell", "os", "run_windows")):
                body = [None]
            entries["mise:" + name] = (config, deps, body)
    # Cargo strings split on whitespace. Arrays already contain literal arguments.
    cargo = [f for f in CARGO_CONFIGS if read(root, f) is not None]
    if len(cargo) > 1:
        raise ValueError("multiple Cargo configurations require review")
    if cargo:
        config = cargo[0]
        for name, value in tomllib.loads(read(root, config).decode()).get("alias", {}).items():
            if name in CARGO_BUILTINS or not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_.-]*", name):
                continue
            args = value.split() if isinstance(value, str) else value
            if not isinstance(args, list) or not args or not all(isinstance(a, str) and a for a in args):
                raise ValueError("invalid Cargo alias")
            entries["cargo:" + name] = (config, [], [shlex.join(["cargo", *args])])
    return entries


def flag(value):
    # Do not evaluate Actions expressions, including arbitrary Boolean algebra.
    if isinstance(value, str):
        value = value.strip()
        if value.startswith("${{") and value.endswith("}}"):
            value = value[3:-2].strip()
        value = value.lower()
    if value in (True, "true"):
        return "true"
    if value in (False, "false"):
        return "false"
    return "expression"


def context(doc, job, step):
    events = doc.get("on", doc.get(True))
    spec = events.get("pull_request") if isinstance(events, dict) else None
    conditions = [flag(obj["if"]) for obj in (job, step) if "if" in obj]
    ignores = [flag(obj.get("continue-on-error", False)) for obj in (job, step)]
    if "false" in conditions or any(not TASKS["_runs_on_pull_requests"](obj.get("if")) for obj in (job, step)):
        trigger = "disabled"
    elif not events:
        trigger = "unknown"
    elif not TASKS["_on_pull_request"](doc):
        names = [events] if isinstance(events, str) else list(events)
        trigger = "manual" if names == ["workflow_dispatch"] else "no-direct-pr"
    elif ("expression" in conditions or job.get("needs") or
          spec and (set(spec) - {"types"} or "synchronize" not in spec.get("types", []))):
        trigger = "conditional"
    else:
        trigger = "pr-declared"
    tolerance = "allowed" if "true" in ignores else "unknown" if "expression" in ignores else "default"
    return f"{trigger}, continue-on-error={tolerance}"


def callers(root):
    workflows = local(root, ".github/workflows")
    for path in sorted(workflows.glob("*.y*ml")):
        source = path.relative_to(root).as_posix()
        read(root, source)
        doc = TASKS["load_yaml"](path)
        for name, job in doc.get("jobs", {}).items():
            for index, step in enumerate(job.get("steps", [])):
                if "run" not in step:
                    continue
                where = f"{source}#jobs.{name}.steps[{index}]"
                scoped = "working-directory" in step or any(
                    "working-directory" in obj.get("defaults", {}).get("run", {})
                    for obj in (doc, job))
                yield "ci", where, None if scoped else step["run"], context(doc, job, step)
    for name in TASKS["AGENT_DOCS"]:
        raw = read(root, name)
        if raw:
            for number, line in enumerate(raw.decode().splitlines(), 1):
                # Instructions are mentions. Skip explicit prohibitions and prose outside code spans.
                if re.search(r"\b(?:do not|don't|never|avoid|deprecated|instead of)\b", line, re.I):
                    continue
                for cmd in TASKS["command_spans"](line):
                    yield "agent", f"{name}:{number}", cmd, None


def split(script):
    if not isinstance(script, str) or any(c in script for c in ("$", "<", ">", chr(96), "{{", "\\\n")):
        return [None]
    # Quoted separators lose their quoting in shlex. Never reinterpret them as commands.
    if any(q in script for q in ("'", '"')) and any(c in script for c in ";&|"):
        return [None]
    lexer = shlex.shlex(script, posix=True, punctuation_chars=";&|()")
    lexer.whitespace_split = True
    parts = [[]]
    try:
        for word in lexer:
            if word in {"&&", ";"}:
                parts.append([])
            elif word in {"|", "||", "&", "(", ")"}:
                return [None]
            else:
                parts[-1].append(word)
    except ValueError:
        return [None]
    return [p for p in parts if p]


def reference(argv, entries):
    prog, *args = argv
    if prog == "cargo" and args and "cargo:" + args[0] in entries:
        return "cargo:" + args[0]
    if prog == "mise" and args[:1] in (["run"], ["r"]) and len(args) > 1:
        return "mise:" + args[1]
    if prog in MANAGERS and args:
        if args[0] in {"run", "run-script"} and len(args) > 1:
            return "npm:" + args[1]
        if args[0] == "test" or (prog != "npm" and "npm:" + args[0] in entries):
            return "npm:" + args[0]
    return None


def options(argv):
    # In compiler mode -d emits declarations. In build mode it means --dry.
    compiler = argv[0] in {"tsc", "vue-tsc"}
    build = compiler and len(argv) > 1 and argv[1].lower() in {"-b", "--build"}
    for i, arg in enumerate(argv[1:], 1):
        flag = arg.lower()
        if build and flag == "-d":
            flag = "--dry"
        if (compiler and flag in {"--nocheck", "--dry", "--clean", "--showconfig", "--listfilesonly"}
                and argv[i + 1:i + 2] == ["false"]):
            continue
        yield flag


def classify(argv, checks):
    if argv[0] in MANAGERS and argv[1:2] == ["exec"]:
        argv = argv[2:]
    if argv and argv[0] in {"npx", "bunx"}:
        argv = argv[1:]
    if not argv:
        return None
    if argv[0].startswith("./node_modules/.bin/"):
        argv = [Path(argv[0]).name, *argv[1:]]
    for key, rules in checks.items():
        if any(argv[:len(prefix)] == prefix for prefix in rules["commands"]):
            excluded = {flag.lower() for flag in rules["exclude"]} | FLAGS
            if excluded.intersection(options(argv)):
                return ""
            return key
    if argv[0] in {"echo", "printf", "true", "false", ":", "pwd"}:
        return ""
    return None


def bindings(root, records):
    result = {}
    for item in records:
        raw = read(root, item["source"])
        argv = tuple(item["argv"])
        if not argv or item["source"] not in argv or argv in result:
            raise ValueError("binding needs a unique invocation containing its source")
        if raw is None or hashlib.sha256(raw).hexdigest() != item["sha256"]:
            raise ValueError("stale binding: " + item["source"])
        result[argv] = item
    return result


def inventory(root, checks, annotations):
    entries = tasks(root)
    reviewed = bindings(root, annotations)
    routes = []
    visits = 0

    def visit(caller, location, script, gate=None, chain=(), evidence=()):
        nonlocal visits
        visits += 1
        if visits > 20000:
            raise ValueError("task expansion limit reached")

        def record(status, check=None, trace=chain, sources=evidence):
            routes.append(dict(caller=caller, location=location, chain=trace,
                               sources=sources, status=status, check=check, context=gate))

        if isinstance(script, str) and ("<<" in script or re.search(
                r"(?:^|[;&|\n])\s*(?:cd|pushd|popd)\b", script)):
            record("unknown")
            return
        for line in (script.splitlines() if isinstance(script, str) else [None]):
            for argv in split(line):
                if not argv or len(chain) >= 32:
                    record("unknown")
                    continue
                if argv[0] in MANAGERS | {"mise"} and (
                        "--" in argv or argv[1:2] in (["run"], ["run-script"], ["r"])
                        and any(arg.startswith("-") for arg in argv[2:])):
                    record("unknown")
                    continue
                if argv[0] == "cargo" and len(argv) > 1 and argv[1].startswith("+"):
                    argv = ["cargo", *argv[2:]]
                task = reference(argv, entries)
                if task:
                    trail = (*chain, task)
                    if (task in chain or task.startswith("mise://") or
                            (task.startswith("cargo:") and len(argv) != 2) or
                            (task.startswith("npm:") and argv[1] not in {"run", "run-script"} and len(argv) != 2) or
                            any(x in task for x in ("*", "?", " ", "{"))):
                        record("unknown", trace=trail)
                    elif task not in entries:
                        record("broken", trace=trail)
                    else:
                        source, deps, body = entries[task]
                        commands = ["mise run " + shlex.quote(d) if d else None for d in deps]
                        for cmd in commands + body or [None]:
                            visit(caller, location, cmd, gate, trail, (*evidence, source))
                    continue
                binding = reviewed.get(tuple(argv))
                if binding:
                    key = classify(binding["invokes"], checks)
                    if not key:
                        raise ValueError("binding must list a recognized command")
                    record("reviewed", key, sources=(*evidence, binding["source"]))
                    continue
                key = classify(argv, checks)
                if key:
                    record("declared", key)
                elif key is None:
                    record("unknown")
                else:
                    record("none")

    for name in sorted(entries):
        runner, task = name.split(":", 1)
        verb = "" if runner == "cargo" else "run "
        visit("local", name, f"{runner} {verb}{shlex.quote(task)}")
    for row in callers(root):
        visit(*row)
    return routes


def summaries(routes, checks):
    for check in sorted(checks):
        # Keep every declaration in routes for review. Only PR candidates
        # with normal failure handling count towards shared routing.
        paths = [r for r in routes if r["check"] == check and
                 (r["caller"] != "ci" or r["context"] in {
                     "pr-declared, continue-on-error=default",
                     "conditional, continue-on-error=default"})]
        by = {role: sorted({r["chain"][-1] for r in paths if r["caller"] == role and r["chain"]})
              for role in ("local", "ci", "agent")}
        shared = sorted(set(by["ci"]) & set(by["agent"]))
        direct = sorted({r["location"] for r in paths if not r["chain"]})
        yield dict(practice=check, **by, shared=shared, direct=direct)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, nargs="?", default=Path.cwd())
    parser.add_argument("--checks", type=Path, default=HERE / "checks.json")
    parser.add_argument("--bindings", type=Path)
    parser.add_argument("--records", action="store_true")
    args = parser.parse_args()
    checks = json.loads(args.checks.read_text())
    if not args.root.is_dir() or not checks:
        raise ValueError("expected checkout and checks")
    hints = json.loads(args.bindings.read_text()) if args.bindings else []
    routes = inventory(args.root.resolve(), checks, hints)
    summary = list(summaries(routes, checks))
    if args.records:
        for row in summary:
            print(json.dumps(dict(type="record", kind="practice",
                                  externalId="practice:" + row["practice"], data=row)))
    else:
        print(json.dumps(dict(summary=summary, routes=routes), indent=2))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, KeyError, TypeError) as error:
        sys.exit(f"Inventory unavailable: {error}")
