"""Compose trusted declarations over untrusted checkout data. No shell execution."""
import json
from pathlib import Path
import re
import runpy
import shlex
import tomllib

import yaml

HERE = Path(__file__).resolve().parent
LEGACY = runpy.run_path(str(HERE / "discover.py"))
read = LEGACY["read"]
local = LEGACY["local"]


def strings(items):
    return isinstance(items, list) and all(isinstance(item, str) and item for item in items)


def declarations(folder):
    """Reject collisions instead of letting file order decide what a command means."""
    packs, owners = {}, {}
    for path in sorted(folder.glob("*.json")):
        pack = json.loads(path.read_bytes())
        name, kind = pack["name"], pack["kind"]
        if pack["version"] != 1 or name != path.stem or not pack["limits"]:
            raise ValueError(f"invalid declaration: {path}")
        slots = []
        if kind == "practice":
            if not pack["commands"] or not all(cmd and strings(cmd) for cmd in pack["commands"]):
                raise ValueError(f"expected command prefixes in {path}")
            slots = [("practice", pack["practice"])]
            for cmd in pack["commands"]:
                for other in owners:
                    if other[0] == "command" and (list(other[1:]) == cmd[:len(other)-1]
                                                   or list(other[1:len(cmd)+1]) == cmd):
                        raise ValueError(f"ambiguous command prefix in {path}")
                slots.append(("command", *cmd))
            fields = ["exclude"]
        elif kind == "runner" and pack["format"] in {"scripts", "alias", "tasks"}:
            fields = ["files", "programs", *(key for key in ("verbs", "short", "wrappers") if key in pack)]
            slots = [("program", prog) for prog in pack["programs"] + pack.get("wrappers", [])]
        elif kind == "caller" and pack["format"] == "actions":
            fields = ["workflows", "guides"]
            slots = [("caller", "actions")]
        else:
            raise ValueError(f"unsupported declaration: {path}")
        for key in fields:
            if not strings(pack[key]):
                raise ValueError(f"expected a list of strings for {key} in {path}")
        for slot in slots:
            if slot in owners:
                raise ValueError(f"duplicate declaration {slot} in {name} and {owners[slot]}")
            owners[slot] = name
        packs[name] = pack
    if not any(p["kind"] == "practice" for p in packs.values()):
        raise ValueError("no practice declarations")
    return packs


def tasks(root, packs):
    for name, pack in packs.items():
        if pack["kind"] != "runner":
            continue
        configs = {p: raw for p in pack["files"] if (raw := read(root, p)) is not None}
        if len(configs) > 1:
            raise ValueError(f"ambiguous {name} definitions")
        for path, raw in configs.items():
            style = pack["format"]
            obj = json.loads(raw) if style == "scripts" else tomllib.loads(raw.decode())
            for key, value in obj.get(style, {}).items():
                body = [value]
                if style == "tasks":
                    spec = value if isinstance(value, dict) else {"run": value}
                    if not set(spec) & {"dir", "file", "shell", "os", "run_windows"}:
                        deps = LEGACY["items"](spec.get("depends", []))
                        verb = pack["programs"][0] + " " + pack["verbs"][0] + " "
                        body = [verb + shlex.quote(d) if isinstance(d, str) else None for d in deps]
                        for item in LEGACY["items"](spec.get("run", [])):
                            if isinstance(item, dict) and set(item) == {"task"}:
                                item = verb + shlex.quote(item["task"])
                            body.append(item)
                elif style == "alias":
                    if strings(value):
                        value = shlex.join(value)
                    body = [pack["programs"][0] + " " + value if isinstance(value, str) else None]
                yield f"{name}:{key}", (path, body or [None])


def guides(raw):
    fenced = False
    for number, line in enumerate(raw.decode().splitlines(), 1):
        if line.lstrip().startswith(("```", "~~~")):
            fenced = not fenced
        elif not re.search(r"\b(do not|don't|never|avoid|deprecated|instead of)\b", line, re.I):
            for span in [line.strip()] if fenced else LEGACY["TASKS"]["command_spans"](line):
                if span and not span.startswith("#"):
                    yield number, span


def callers(root, pack):
    for pattern in pack["workflows"]:
        if Path(pattern).is_absolute() or ".." in Path(pattern).parts:
            raise ValueError("expected a checkout-relative workflow glob")
        for path in sorted(root.glob(pattern)):
            source = path.relative_to(root).as_posix()
            doc = yaml.safe_load(read(root, source)) or {}
            for key, job in doc.get("jobs", {}).items():
                where = f"{source}#jobs.{key}"
                if "uses" in job:
                    yield "ci", where, ".", None, "delegated"
                directory = "."
                for scope in (doc, job):
                    directory = scope.get("defaults", {}).get("run", {}).get("working-directory", directory)
                for i, step in enumerate(job.get("steps", [])):
                    loc = f"{where}.steps[{i}]"
                    if "run" in step:
                        context = REVIEW["context"](doc, job, step)
                        yield "ci", loc, step.get("working-directory", directory), step["run"], context
                    elif "uses" in step:
                        yield "ci", loc, ".", None, "delegated"
    for path in pack["guides"]:
        if raw := read(root, path):
            for number, command in guides(raw):
                yield "guide", f"{path}:{number}", ".", command, "mention"


REVIEW = runpy.run_path(str(HERE / "review.py"))


def resolve(argv, packs, entries):
    """Return a task, a practice, a non-check or an unresolved command."""
    while argv and (argv[0] == "env" or re.fullmatch(r"[A-Za-z_]\w*=.*", argv[0])):
        argv = argv[1:]
    if not argv:
        return "unknown", None
    prog, *args = argv
    for name, pack in packs.items():
        if pack["kind"] != "runner":
            continue
        if prog in pack.get("wrappers", []):
            argv = args
            break
        if prog not in pack["programs"] or not args:
            continue
        if pack.get("toolchain") and args[0].startswith("+"):
            args = args[1:]
            argv = [prog, *args]
        if not args:
            return "unknown", None
        if pack["format"] == "scripts" and args[0] == "exec":
            argv = args[1:]
            break
        if args[0] in pack.get("verbs", []):
            # A caller can forward flags that disable or redirect the check.
            if len(args) != 2 or args[1].startswith("-"):
                return "unknown", None
            return "task", name + ":" + args[1]
        if (prog in pack.get("short", []) or (pack["format"] == "scripts" and args[0] == "test")):
            key = name + ":" + args[0]
            if key in entries:
                return ("task", key) if len(args) == 1 else ("unknown", None)
    if not argv or not argv[0]:
        return "unknown", None
    if argv[0].startswith("./node_modules/.bin/"):
        argv = [Path(argv[0]).name, *argv[1:]]
    for pack in packs.values():
        if pack["kind"] == "practice" and any(argv[:len(p)] == p for p in pack["commands"]):
            if ({"-h", "--help", "--version"} | set(pack["exclude"])).intersection(argv[1:]):
                return "disabled", None
            return "declared", pack["practice"]
    return "unknown", None


def trace(root, packs, bindings=()):
    """Bound expansion and keep provenance for each edge. Never chase a link."""
    reviewed = LEGACY["bindings"](root, bindings)
    directories = {root: dict(tasks(root, packs))}
    result = []
    visits = 0

    def visit(role, loc, folder, script, context, chain=(), sources=()):
        nonlocal visits
        visits += 1
        if visits > 20000:
            raise ValueError("task expansion limit reached")

        def emit(status, check=None, evidence=sources):
            result.append(dict(caller=role, location=loc, context=context, chain=chain,
                               sources=evidence, status=status, check=check))

        if (not isinstance(script, str) or len(chain) >= 32 or "<<" in script or
                not isinstance(folder, str) or re.search(r"[$*?{}]", folder)
                or Path(folder).is_absolute() or ".." in Path(folder).parts):
            emit("unknown")
            return
        base = local(root, folder)
        if not base.is_dir():
            emit("unknown")
            return
        if base not in directories:
            if len(directories) >= 256:
                raise ValueError("directory limit reached")
            directories[base] = dict(tasks(base, packs))
        entries = directories[base]
        for line in script.splitlines():
            if line.lstrip().startswith("#"):
                continue
            if line.rstrip().endswith(chr(92)):
                emit("unknown")
                return
            for argv in LEGACY["split"](line):
                if not argv:
                    emit("unknown")
                    if re.search(r"(?:^|[;&|]\s*)\s*(?:cd|pushd|popd|source|eval)\s", line):
                        return
                    continue
                if argv[0] in {"cd", "pushd", "popd", "eval", "source", "."}:
                    emit("unknown")
                    return
                if base == root and (hint := reviewed.get(tuple(argv))):
                    status, check = resolve(hint["invokes"], packs, entries)
                    if status != "declared":
                        raise ValueError("binding needs a known terminal command")
                    emit("reviewed", check, (*sources, hint["source"]))
                    continue
                status, key = resolve(argv, packs, entries)
                if status != "task":
                    emit(status, key)
                elif key not in entries or key in chain:
                    emit("broken")
                else:
                    path, body = entries[key]
                    for cmd in body:
                        visit(role, loc, folder, cmd, context, (*chain, key),
                              (*sources, str(Path(folder) / path)))

    for key, (path, body) in sorted(directories[root].items()):
        for cmd in body:
            visit("local", key, ".", cmd, "task", (key,), (path,))
    for pack in packs.values():
        if pack["kind"] == "caller":
            for row in callers(root, pack):
                visit(*row)
    return result
