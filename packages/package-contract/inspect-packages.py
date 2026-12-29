#!/usr/bin/env python3
"""Print one NDJSON record per Seikika package: the facts behind its contract.

A package's contract is what its consumers write and read: its parameters, the names it emits,
its record shape and its prerequisites (docs/design/package-contract-charter.md). This reads each
`seikika-package.yaml`, its fragments, its README and its public guide, and reports where the
contract is undocumented, unused, contradicted by an example, or leaks a file the package ships.
It reads files only; it runs nothing.

Usage: inspect-packages.py [ROOT] [--packages GLOB ...] [--guides DIR]
"""

import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

import yaml

TYPES = frozenset({"string", "integer", "number", "boolean", "array", "object"})
SEMVER = re.compile(
    r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)"
    r"(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$"
)
PARAM = re.compile(r"\$\{param:([^}\n]+)\}")
PACKAGE_TOKEN = "${seikika:package}"
FENCE = re.compile(r"^([ \t]*)(```|~~~)[ \t]*(yaml|yml)\b[^\n]*\n(.*?)^\1\2[ \t]*$", re.M | re.S)
# The end of a sentence, but not the period of "e.g." or "i.e.".
SENTENCE_END = r"(?<!e\.g)(?<!i\.e)[.!?](?:\s|$)"
# A blank line: hard-wrapped prose continues a sentence across single newlines.
PARAGRAPH_END = r"\n[ \t]*\n"
# A negation that governs the copy verb right after it: "you no longer need to copy x.py",
# "there is nothing to copy", "instead of copying". One elsewhere in the sentence ("if you don't
# use mise, copy x.py") does not.
NEGATED = re.compile(
    r"\b(?:no longer(?: need to)?|no need to|(?:don't|do not|doesn't|does not|won't|will not)(?: need to)?|never|"
    r"nothing to|"
    r"without|instead of)\s+(?:\w+\s+){0,2}$",
    re.I,
)
# Files a package ships to run, as opposed to manifests, docs, schemas and tests.
CODE = frozenset({".py", ".sh", ".bash", ".js", ".mjs", ".cjs", ".ts", ".rb", ".pl", ".go", ".rs"})
SKIP_DIRS = frozenset({"tests", "__pycache__", "node_modules"})
SKIP_FILES = frozenset({".DS_Store", "Thumbs.db"})


def package_dirs(root, globs):
    """The directories under `root` matching `globs` that hold a seikika-package.yaml."""
    found = set()
    for pattern in globs:
        for path in root.glob(pattern):
            if (path / "seikika-package.yaml").is_file():
                found.add(path)
    return sorted(found)


def package_files(directory):
    """The package's own files (not its tests), relative to it, sorted."""
    out = []
    for path in directory.rglob("*"):
        rel = path.relative_to(directory)
        dirs = rel.parts[:-1]
        # Caches, virtualenvs and editor state (.pytest_cache, .venv) are not the package.
        if any(d in SKIP_DIRS or d.startswith(".") for d in dirs) or rel.name in SKIP_FILES:
            continue
        if path.is_file() and path.suffix != ".pyc":
            out.append(rel)
    return sorted(out, key=lambda p: p.as_posix())


def digest(directory, files, root, pages):
    """Twelve hex digits over the package's files, so a review goes stale when one changes."""
    h = hashlib.sha256()
    for rel in files:
        h.update(rel.as_posix().encode() + b"\0")
        h.update((directory / rel).read_bytes() + b"\0")
    # Published guidance lives outside the package. Keep no-guide digests stable.
    for page in sorted(pages):
        h.update(b"\0guide\0" + page.encode() + b"\0")
        h.update(hashlib.sha256((root / page).read_bytes()).digest())
    return h.hexdigest()[:12]


def fragment_paths(directory, manifest):
    """The fragment files, by the loader's rule: a list of globs, or `fragments/*.yaml`."""
    globs = manifest.get("fragments")
    globs = [g for g in globs if isinstance(g, str)] if isinstance(globs, list) else []
    paths = set()
    for pattern in globs or ["fragments/*.yaml"]:
        if Path(pattern).is_absolute() or ".." in Path(pattern).parts:
            continue  # the loader expands globs inside the package only
        paths.update(p for p in directory.glob(pattern) if p.is_file())
    return sorted(paths)


def job_commands(document):
    """The argv of each runner job a fragment declares, when the fragment fixes it as a list."""
    for connector in document.get("connectors") or []:
        if not isinstance(connector, dict):
            continue
        config = connector.get("config")
        jobs = config.get("jobs") if isinstance(config, dict) else None
        for job in jobs if isinstance(jobs, list) else []:
            command = job.get("command") if isinstance(job, dict) else None
            if isinstance(command, list) and command and all(isinstance(a, str) for a in command):
                yield command  # a whole `${param:command}` is the consumer's program


def job_programs(document):
    """The program each job runs, when the fragment fixes it: not a parameter, a shipped file run
    directly through the package token, or Seikika itself."""
    return [
        command[0] for command in job_commands(document)
        if "${" not in command[0] and not command[0].startswith("seikika")
    ]


def fragment_paths_to_scripts(document, scripts):
    """Shipped scripts a job names by a path other than the package token, which a consumer must
    therefore have copied there."""
    found = set()
    for command in job_commands(document):
        for arg in command:
            if PACKAGE_TOKEN in arg:
                continue
            # Not a derived name such as `--out=list-tasks.py.json`.
            found.update(name for name in scripts if re.search(rf"(?<![\w.-]){re.escape(name)}(?![\w.-])", arg))
    return found


def mentions(text, program):
    """Whether prose names `program`: `python3` is named by `Python 3` too."""
    prose = re.sub(r"([a-z])[ \t]+(\d)", r"\1\2", text.lower())
    return re.search(rf"(?<![\w.-]){re.escape(program.lower())}(?![\w-])", prose) is not None


def examples(path, text, aliases, others):
    """`(line, with)` for each YAML block in `text` that includes this package: by one of its
    `aliases`, or by a local path (a vendored copy) that names none of the `others`."""
    out = []
    for match in FENCE.finditer(text):
        try:
            doc = yaml.safe_load(match.group(4))
        except yaml.YAMLError:
            continue
        includes = doc.get("include") if isinstance(doc, dict) else None
        for item in includes if isinstance(includes, list) else []:
            if not isinstance(item, dict) or not isinstance(item.get("package"), str):
                continue
            spec = item["package"].split("@", 1)[0].rstrip("/")
            last = spec.rsplit("/", 1)[-1]
            if last in aliases or spec.startswith(".") and last not in others:
                line = text[: match.start()].count("\n") + 1
                out.append((f"{path}:{line}", item.get("with") or {}))
    return out


def tested(directory):
    """Whether `tests/seikika.yaml` includes the package as a consumer would: `package: ..`."""
    portal = directory / "tests" / "seikika.yaml"
    try:
        doc = yaml.safe_load(portal.read_text(encoding="utf-8")) if portal.is_file() else None
    except yaml.YAMLError:
        return False
    includes = doc.get("include") if isinstance(doc, dict) else None
    return any(
        isinstance(item, dict) and str(item.get("package", "")).rstrip("/") == ".."
        for item in includes if isinstance(includes, list)
    ) if isinstance(includes, list) else False


def guide_files(root, guides, aliases):
    if not guides:
        return []
    base = root / guides
    out = []
    for alias in sorted(aliases):
        for suffix in (".md", ".mdx"):
            page = base / f"{alias}{suffix}"
            if page.is_file():
                out.append(page)
        sub = base / alias
        if sub.is_dir():
            out.extend(sorted(p for p in sub.rglob("*") if p.suffix in (".md", ".mdx")))
    return list(dict.fromkeys(out))


def leaks(scripts, sources):
    """Shipped scripts a consumer is shown by name: in an example's `with:`, a parameter default,
    or an instruction to copy one."""
    found = set()
    for name in scripts:
        word = re.compile(rf"(?<![\w.-]){re.escape(name)}(?![\w-])")
        # Within one sentence: a period inside "e.g." or a file name does not end it.
        copy = re.compile(
            rf"\b[Cc]op(?:y|ied|ying)\b(?:(?!{SENTENCE_END}|{PARAGRAPH_END})[\s\S])*?(?<![\w.-]){re.escape(name)}(?![\w-])"
        )
        for kind, text in sources:
            if kind == "value":
                hit = word.search(text)
            else:
                hit = next((m for m in copy.finditer(text) if not negated(text, m.start())), None)
            if hit:
                found.add(name)
    return sorted(found)


def negated(text, at):
    """Whether the sentence before `at` says not to copy."""
    ends = [m.end() for m in re.finditer(f"{SENTENCE_END}|{PARAGRAPH_END}", text[:at])]
    start = max([0] + ends)
    before = " ".join(text[start:at].replace("\u2019", "'").split())
    return NEGATED.search(before + " ") is not None


def used_parameters(fragment_text, params):
    """The names the fragments read. A default is read with its parameter, so what it names counts too."""
    found = set()
    pending = PARAM.findall(fragment_text)
    while pending:
        name = pending.pop()
        if name not in found:
            found.add(name)
            declared = params.get(name)
            if isinstance(declared, dict):
                pending += PARAM.findall(json.dumps(declared.get("default")))
    return found


def inspect(root, directory, guides, others=frozenset()):
    manifest = yaml.safe_load((directory / "seikika-package.yaml").read_text(encoding="utf-8")) or {}
    if not isinstance(manifest, dict):
        raise ValueError("seikika-package.yaml is not a mapping")
    rel = directory.relative_to(root).as_posix() if directory != root else "."
    name = str(manifest.get("name") or directory.name)
    aliases = {directory.name, name}
    params = manifest.get("parameters") or {}
    params = params if isinstance(params, dict) else {}
    fragments = fragment_paths(directory, manifest)
    fragment_text = "\n".join(p.read_text(encoding="utf-8") for p in fragments)
    referenced = used_parameters(fragment_text, params)
    documents = []
    for path in fragments:
        try:
            documents += [d for d in yaml.safe_load_all(path.read_text(encoding="utf-8")) if isinstance(d, dict)]
        except yaml.YAMLError:
            pass
    programs = [p for doc in documents for p in job_programs(doc)]

    readme_path = directory / "README.md"
    readme = readme_path.read_text(encoding="utf-8") if readme_path.is_file() else ""
    pages = [p.relative_to(root).as_posix() for p in guide_files(root, guides, aliases)]
    docs = [(f"{rel}/README.md", readme)] if readme else []
    docs += [(page, (root / page).read_text(encoding="utf-8")) for page in pages]

    required = sorted(k for k, v in params.items() if isinstance(v, dict) and "default" not in v)
    deprecated = {k: v.get("deprecated") for k, v in params.items() if isinstance(v, dict) and "deprecated" in v}
    example_list = [e for path, text in docs for e in examples(path, text, aliases, others - aliases)]
    example_errors = []
    for where, values in example_list:
        values = values if isinstance(values, dict) else {}
        example_errors += [f"{where} sets undeclared `{k}`" for k in sorted(values) if k not in params]
        example_errors += [f"{where} omits required `{k}`" for k in required if k not in values]

    files = package_files(directory)
    # Files under examples/ are templates a consumer adapts into a producer they own (P2).
    scripts = sorted({p.name for p in files if p.suffix in CODE and p.parts[0] not in ("fragments", "examples")})
    # A default that runs a shipped file through the package token names no path a consumer sees.
    defaults = [
        re.sub(r"\$\{seikika:package\}/[^\"\s]*", "", json.dumps(v.get("default"), default=str))
        for v in params.values() if isinstance(v, dict)
    ]
    # YAML reads `2026-01-01` as a date, which JSON has no type for.
    sources = [("value", json.dumps(w, default=str)) for _, w in example_list] + [("value", d) for d in defaults]
    sources += [("prose", text) for _, text in docs]
    needed = sorted(set(programs))

    data = {
        "path": rel,
        "name": name,
        "version": str(manifest.get("version") or ""),
        "semver": bool(SEMVER.match(str(manifest.get("version") or ""))),
        "description": " ".join(str(manifest.get("description") or "").split()),
        "parameters": sorted(params),
        "requiredParameters": required,
        "untypedParameters": sorted(
            k for k, v in params.items() if not isinstance(v, dict) or v.get("type") not in TYPES
        ),
        "undescribedParameters": sorted(
            k for k, v in params.items() if not isinstance(v, dict) or not str(v.get("description") or "").strip()
        ),
        "unusedParameters": sorted(k for k in params if k not in referenced and k not in deprecated),
        "undeclaredReferences": sorted(referenced - set(params)),
        "deprecatedParameters": sorted(deprecated),
        "deprecatedWithoutReplacement": sorted(
            k for k, v in deprecated.items() if not isinstance(v, str) or not v.strip()
        ),
        "examples": len(example_list),
        "exampleErrors": example_errors,
        "guides": pages,
        "scripts": scripts,
        "leakedFiles": sorted(
            set(leaks(scripts, sources)).union(*(fragment_paths_to_scripts(d, scripts) for d in documents))
        ),
        "runsOwnCode": "${seikika:package}" in fragment_text,
        "programs": needed,
        "unnamedPrograms": sorted(p for p in needed if not any(mentions(text, p) for _, text in docs)),
        "tested": tested(directory),
        "hash": digest(directory, files, root, pages),
    }
    return {"type": "record", "kind": "package", "externalId": f"package:{rel}", "data": data}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("root", nargs="?", default=".", type=Path, help="the checkout to read")
    parser.add_argument("--packages", action="append", default=[], metavar="GLOB",
                        help="directories to read, relative to ROOT (default: packages/*); a JSON list also works")
    parser.add_argument("--guides", default="", metavar="DIR",
                        help="where public guides live, relative to ROOT: DIR/<package>.md and DIR/<package>/")
    args = parser.parse_args(argv)
    globs = []
    for value in args.packages:
        try:
            more = json.loads(value) if value.startswith("[") else [value]
        except json.JSONDecodeError as error:
            parser.error(f"--packages {value!r} is not a JSON list: {error}")
        if not all(isinstance(g, str) for g in more):
            parser.error("--packages takes globs, or a JSON list of glob strings")
        globs.extend(more)
    for glob in globs:
        if Path(glob).is_absolute() or ".." in Path(glob).parts:
            parser.error(f"--packages {glob!r} must stay inside ROOT")
    # An explicit empty list (the package's `packages: []`) reads nothing.
    directories = package_dirs(args.root, globs if args.packages else ["packages/*"])
    names = frozenset(d.name for d in directories)
    for directory in directories:
        try:
            record = inspect(args.root, directory, args.guides, names)
        except Exception as error:
            # One unreadable package must not hide the others: the runner drops every record of a
            # job that fails, so report it and go on. It gets no record, so it never reads as a pass.
            print(f"{directory}: {error}", file=sys.stderr)
            continue
        print(json.dumps(record, sort_keys=True, default=str))
    return 0


if __name__ == "__main__":
    sys.exit(main())
