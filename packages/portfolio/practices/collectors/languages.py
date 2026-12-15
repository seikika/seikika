"""Evidence of tool use in source files. Input is always data, including workflows."""
from collections import deque
import json
from pathlib import PurePosixPath
import re

import yaml

from .golang import ACTIONS, FILES, commands
from .observe import EXTRA, HIST, MANIFESTS

# Each entry is a narrow positive signal. Treat stores of dependencies and comments as non-executable.
TOOLS = {
    "rust.test": r"cargo\s+(?:\+[\w.-]+\s+)?(?:test\b|nextest\s+run\b)",
    "rust.lint": r"cargo\s+(?:\+[\w.-]+\s+)?clippy\b",
    "rust.format": r"(?:cargo\s+(?:\+[\w.-]+\s+)?fmt|rustfmt)\b",
    "rust.check": r"cargo\s+(?:\+[\w.-]+\s+)?check\b",
    "rust.audit": r"cargo\s+(?:audit\b|deny\s+check\b)",
    "js.test": r"(?:(?:npm|yarn|pnpm|bun)\s+(?:run\s+)?test\b|(?:jest|vitest|mocha|ava)\b|node\s+--test\b)",
    "js.lint": r"(?:eslint\b|biome\s+(?:lint|check|ci)\b)",
    "js.format": r"(?:prettier\b|biome\s+format\b)",
    "js.check": r"(?:tsc|vue-tsc)\b",
    "js.audit": r"(?:npm|pnpm|yarn)\s+audit\b",
    "python.test": r"(?:pytest|unittest)\b",
    "python.lint": r"(?:ruff\s+check|flake8|pylint)\b",
    "python.format": r"(?:black|ruff\s+format|isort)\b",
    "python.check": r"(?:mypy|pyright)\b",
    "python.audit": r"pip-audit\b",
}
PREFIX = r"^(?:[\w]+=\S+\s+)*(?:(?:npx|uv run|poetry run|pipenv run|pnpm exec|yarn|python[3.]* -m)\s+)*"
COMPILED = {k: re.compile(PREFIX + v) for k, v in TOOLS.items()}
PATH = re.compile(r"(?:\./)?(?:[\w.-]+/)*[\w.-]+\.(?:sh|bash|mk|make|ya?ml)$")
MAKE = ("GNUmakefile", "Makefile")


def safe_path(name):
    return (len(name) <= 160 and bool(re.fullmatch(r"[\w./-]+", name))
            and not name.startswith(("/", "-")) and ".." not in PurePosixPath(name).parts)


def invocation(line):
    result = set()
    commands(line, result)
    # gotestsum forwards the explicit argv after its separator, including continued shell lines.
    forwarded = re.search(r"\bgotestsum\b[^#;]*?\s--raw-command\s+--\s+(go\s+test\b[^#;]*)", line)
    if forwarded and not re.match(r"\s*(?:#|echo\b|printf\b)", line):
        commands(forwarded[1], result)
    result = {"go." + k for k in result}
    for part in re.split(r"&&|\|\||[;|]", line.split("#")[0]):
        part = part.strip().lstrip("@-+")
        result.update(k for k, rx in COMPILED.items() if rx.match(part))
    return result


def scripts(path, text, hits, refs):
    """Yield only shell lines, extracting structurally defined workflow uses and Make includes."""
    if path == "package.json":
        for command in json.loads(text).get("scripts", {}).values():
            if isinstance(command, str):
                yield command
    elif path.endswith((".yml", ".yaml")):
        workflow = yaml.load(text, Loader=getattr(yaml, "CSafeLoader", yaml.SafeLoader)) or {}
        for job in [*workflow.get("jobs", {}).values(), workflow.get("runs", {})]:
            for step in [job, *job.get("steps", [])]:
                action = str(step.get("uses", "")).split("@")[0]
                if action.lower() in ACTIONS:
                    hits.add("go." + ACTIONS[action.lower()])
                if action.startswith("./") and safe_path(action):
                    local = action[2:]
                    if local.endswith((".yml", ".yaml")):
                        refs.add(local)
                    else:
                        refs.update([local + "/action.yaml", local + "/action.yml"])
                if isinstance(step.get("run"), str):
                    yield step["run"]
    elif path.endswith((".sh", ".bash")):
        yield text
    elif PurePosixPath(path).name in MAKE or path.endswith((".mk", ".make")):
        if re.fullmatch(r"[\w.-]+(?:/[\w.-]+)+", text.strip()):
            refs.add(text.strip())
        for line in text.splitlines():
            if line.startswith("\t"):
                yield line
            elif match := re.match(r"-?include\s+([\w./-]+)\s*$", line):
                refs.add(match[1])


def scan(path, blob):
    hits, refs = set(), set()
    text = blob.get("text") if blob else None
    if not isinstance(text, str) or len(text) > 300000:
        return hits, refs, False
    if path.startswith(".golangci.") and text.strip():
        hits.add("go.config")
    try:
        for script in scripts(path, text, hits, refs):
            for line in script.replace("\\\n", " ").splitlines():
                hits.update(invocation(line))
                for part in re.split(r"&&|\|\||[;|]", line.split("#")[0]):
                    command = part.strip().lstrip("@-+")
                    if re.match(r"(?:make|\$\(MAKE\))(?:\s|$)", command):
                        refs.add("Makefile")
                    match = re.match(r"(?:(?:bash|sh|source|\.)\s+)?(\S+)", command)
                    if match and PATH.fullmatch(match[1]) and match[1].endswith((".sh", ".bash")):
                        refs.add(match[1])
                    if re.match(r"(npm run|yarn|pnpm|npm test)\b", command):
                        refs.add("package.json")
    except (ValueError, TypeError, AttributeError, RecursionError, yaml.YAMLError):
        return set(), set(), False
    return hits, {p.removeprefix("./") for p in refs if safe_path(p)}, True


def files_for(record, keys):
    files = {p: record["b"+str(i)] for i, p in enumerate(keys)}
    for entry in (record.get("flows") or {}).get("entries", []):
        if entry["name"].endswith((".yaml", ".yml")):
            files[".github/workflows/" + entry["name"]] = entry["object"]
    return {k: v for k, v in files.items() if v is not None}


def current(source, extra):
    return {**files_for(source, FILES), **files_for(extra, EXTRA)}


def inspect(files, children=None):
    roots = {k: next(p for p in paths if p in files) for k, paths in MANIFESTS.items() if any(p in files for p in paths)}
    found, skipped, missing = {}, [], set()
    todo = deque([(name,) for name in sorted(files) if name in HIST or name.startswith(".github/workflows/")])
    seen = set()
    while todo:
        chain = todo.popleft()
        path = chain[-1]
        if path in seen:
            continue
        seen.add(path)
        if path not in files and path not in (children or {}):
            missing.add(path)
            continue
        blob = files.get(path) or (children or {}).get(path)
        if blob is None:
            continue
        hits, refs, readable = scan(path, blob)
        if not readable:
            skipped.append(path)
        for key in sorted(hits):
            if key.split(".")[0] in roots:
                found.setdefault(key, list(chain))
        if children is not None and len(chain) <= 3:
            todo.extend((*chain, target) for target in sorted(refs))
    return dict(roots=roots, found=found, skipped=skipped), sorted(missing)
