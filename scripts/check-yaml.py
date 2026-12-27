#!/usr/bin/env python3
"""Check (or, with --write, apply) Yamark formatting on every tracked YAML file CI checks (D97).

The generated pnpm-lock.yaml and .github/workflows/release.yml, which `dist plan` owns (D98),
are excluded, and so are Helm's templates, which are YAML only once Helm has filled them in. One list for `mise run check:yaml`, scripts/check-generated.sh and CI, instead of a
shell substitution in each.

Yamark versions format differently, so the `yamark` on PATH must be the version
scripts/requirements-yamark.txt pins, which CI installs. `yamark` has no --version flag: the
version is read from the pip package that installed the executable, as this python3 sees it.
Exit status: Yamark's own (0, or 1 when a file is not formatted), 2 for missing or wrong-version
Yamark, 3 when a tracked YAML file is missing from the checkout, or 4 when --write restored
files whose content Yamark would have changed.

Yamark 0.6.1's format is not idempotent: a quoted value in a flow mapping it expands keeps its
quotes until a second pass drops them (#451). So --write formats until --check passes, at most
PASSES times.

Yamark 0.6.1 can also change what a document says and still exit 0: an apostrophe in a plain flow
value swallows the keys after it, and a flow mapping after `---` becomes text that does not parse
(#664). So --write parses each rewritten file before and after, and restores one that differs.
"""

import argparse
import importlib.metadata
from pathlib import Path
import re
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
EXCLUDED = (":!.github/workflows/release.yml", ":!pnpm-lock.yaml", ":!charts/*/templates/*")
REQUIREMENTS = "scripts/requirements-yamark.txt"
INSTALL = f"python3 -m pip install --require-hashes -r {REQUIREMENTS}"
PASSES = 3
CORE = "tag:yaml.org,2002:"
# The plain scalars YAML 1.2's core schema does not read as strings, with the characters each can
# start with. PyYAML's own YAML 1.1 rules would call Yamark's `"on"` -> `on` a changed value, but
# Seikika and Yamark read both as the string "on".
CORE_SCALARS = (
    ("null", r"~|null|Null|NULL|", ["~", "n", "N", ""]),
    ("bool", r"true|True|TRUE|false|False|FALSE", list("tTfF")),
    ("int", r"[-+]?[0-9]+|0o[0-7]+|0x[0-9a-fA-F]+", list("-+0123456789")),
    (
        "float",
        r"[-+]?(\.[0-9]+|[0-9]+(\.[0-9]*)?)([eE][-+]?[0-9]+)?"
        r"|[-+]?\.(inf|Inf|INF)|\.(nan|NaN|NAN)",
        list("-+.0123456789"),
    ),
)


def tracked_yaml():
    out = subprocess.run(
        ["git", "ls-files", "-z", "*.yaml", "*.yml", *EXCLUDED],
        cwd=ROOT,
        check=True,
        capture_output=True,
    ).stdout
    return [path for path in out.decode().split("\0") if path]


def pinned_version(root=ROOT):
    """The `yamark==VERSION` pin in the requirements file CI installs from."""
    found = re.search(r"^yamark==(\S+)", (root / REQUIREMENTS).read_text(), re.M)
    if not found:
        raise SystemExit(f"check-yaml: {REQUIREMENTS} has no yamark== pin")
    return found.group(1)


def installed_version(executable, distributions=importlib.metadata.distributions):
    """The version of the yamark pip package that installed `executable`, or None."""
    target = Path(executable).resolve()
    for dist in distributions():
        if (dist.metadata["Name"] or "").lower() != "yamark":
            continue
        for file in dist.files or []:
            if Path(dist.locate_file(file)).resolve() == target:
                return dist.version
    return None


def version_problem(executable, installed, pinned):
    """Why this yamark cannot check the files, or None when it is the pinned version."""
    if executable is None:
        return f"yamark is not on PATH; install the pinned {pinned}: {INSTALL}"
    if installed is None:
        return (
            f"cannot tell which yamark {executable} is (no pip package this python3 sees "
            f"installed it); install the pinned {pinned} and put it first on PATH: {INSTALL}"
        )
    if installed != pinned:
        return f"yamark {installed} at {executable}, but CI pins {pinned}: {INSTALL}"
    return None


def write_until_stable(executable, files, run, passes=PASSES):
    """Format `files` until `yamark format --check` passes; return the last check's status.

    `run(argv)` runs one yamark command and returns its exit status.
    """
    status = 1
    for attempt in range(1, passes + 1):
        run([executable, "format", *files])
        status = run([executable, "format", "--check", *files])
        if status == 0:
            print(f"check-yaml: formatted {len(files)} files ({attempt} pass(es))")
            return 0
    print(
        f"check-yaml: yamark format still changes files after {passes} passes; "
        "report the input upstream and format the file by hand",
        file=sys.stderr,
    )
    return status


def unformatted(files, passes):
    """The files that `passes(files)` refuses. Yamark says how many there are, but not which."""
    if not files or passes(files):
        return []
    if len(files) == 1:
        return files
    half = len(files) // 2
    return unformatted(files[:half], passes) + unformatted(files[half:], passes)


def core_loader():
    """A PyYAML loader that resolves plain scalars as YAML 1.2 does, or None without PyYAML.

    It needs libyaml, which PyYAML's wheels include: the pure Python parser rejects valid flow
    mappings such as `{question: How good is it?, id: good}`.
    """
    try:
        from yaml import CSafeLoader
    except ImportError:
        return None

    class Loader(CSafeLoader):
        yaml_implicit_resolvers = {}

    for tag, pattern, first in CORE_SCALARS:
        Loader.add_implicit_resolver(CORE + tag, re.compile(rf"^(?:{pattern})$"), first)
    return Loader


def documents(data, loader):
    """The node tree of each YAML document in `data`."""
    import yaml

    return list(yaml.compose_all(data, Loader=loader))


def shown(node):
    text = node.value if isinstance(node.value, str) else f"a {node.id}"
    text = text if len(text) <= 60 else text[:57] + "..."
    return f"{node.tag.removeprefix(CORE)} {text!r}"


def first_difference(before, after):
    """Where two lists of documents first differ, as text, or None when they say the same."""
    if len(before) != len(after):
        return f"{len(before)} document(s) became {len(after)}"
    pairs = [("", old, new) for old, new in zip(before, after)][::-1]
    seen = set()  # aliases share a node, and an anchor can contain itself
    while pairs:
        pair = pairs.pop()
        if isinstance(pair, str):
            return pair
        path, old, new = pair
        if (id(old), id(new)) in seen:
            continue
        seen.add((id(old), id(new)))
        place = f"line {old.start_mark.line + 1}, {path or '/'}"
        if old.tag != new.tag or old.id != new.id:
            return f"{place}: {shown(old)} became {shown(new)}"
        if old.id == "scalar":
            # `~`, `null` and an empty value are one null.
            if old.value != new.value and old.tag != CORE + "null":
                return f"{place}: {shown(old)} became {shown(new)}"
            continue
        children = []
        for index, (left, right) in enumerate(zip(old.value, new.value)):
            if old.id == "mapping":
                name = left[0].value if left[0].id == "scalar" else index
                children.append((f"{path}/{name} (key)", left[0], right[0]))
                children.append((f"{path}/{name}", left[1], right[1]))
            else:
                children.append((f"{path}/{index}", left, right))
        if len(old.value) != len(new.value):
            # Reached only when the shared entries agree: a difference in one says more.
            pairs.append(f"{place}: {len(old.value)} entries became {len(new.value)}")
        pairs.extend(reversed(children))
    return None


def content_change(before, after, loader):
    """How formatting changed what a file says, or None when it did not."""
    from yaml import YAMLError

    try:
        old = documents(before, loader)
    except YAMLError as error:
        return f"cannot compare: the original does not parse: {' '.join(str(error).split())}"
    try:
        new = documents(after, loader)
    except YAMLError as error:
        return f"the result does not parse: {' '.join(str(error).split())}"
    return first_difference(old, new)


def write_safely(executable, files, run, loader, root=ROOT):
    """Format `files`, then restore each one whose content changed; return the exit status."""
    originals = {file: (root / file).read_bytes() for file in files}
    status = write_until_stable(executable, files, run)
    changed = []
    for file, before in originals.items():
        after = (root / file).read_bytes()
        if after == before:
            continue
        change = content_change(before, after, loader)
        if change:
            (root / file).write_bytes(before)
            changed.append(f"  {file}: {change}")
    if not changed:
        return status
    print(
        "check-yaml: yamark changed what these files say, so they were restored unformatted:",
        *changed,
        "Quote the value (an apostrophe in a plain flow value needs it) or write the collection "
        "in block style, then rerun.",
        sep="\n",
        file=sys.stderr,
    )
    return 4


def run_yamark(argv):
    return subprocess.run(argv, cwd=ROOT, check=False).returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument(
        "--write", action="store_true", help="format the files in place"
    )
    args = parser.parse_args()
    files = tracked_yaml()
    missing = [file for file in files if not (ROOT / file).is_file()]
    if missing:
        print("check-yaml: tracked YAML files are missing; stage the deletion or rename:", file=sys.stderr)
        for file in missing:
            print(f"  {file}", file=sys.stderr)
        return 3
    executable = shutil.which("yamark")
    installed = installed_version(executable) if executable else None
    problem = version_problem(executable, installed, pinned_version())
    if problem:
        print(f"check-yaml: {problem}", file=sys.stderr)
        return 2
    if args.write:
        loader = core_loader()
        if loader is None:
            print(
                "check-yaml: --write needs PyYAML with libyaml to verify the result: "
                "python3 -m pip install --require-hashes -r scripts/requirements-report.txt",
                file=sys.stderr,
            )
            return 2
        return write_safely(executable, files, run_yamark, loader)
    status = run_yamark([executable, "format", "--check", *files])
    if status:

        def passes(some):
            quiet = subprocess.run([executable, "format", "--check", *some], cwd=ROOT, capture_output=True)
            return quiet.returncode == 0

        print("check-yaml: format these with python3 scripts/check-yaml.py --write:", file=sys.stderr)
        print(*(f"  {file}" for file in unformatted(files, passes)), sep="\n", file=sys.stderr)
    return status


if __name__ == "__main__":
    sys.exit(main())
