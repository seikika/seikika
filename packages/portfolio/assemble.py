"""Assemble a portal from trusted kit files and an operator's data-only profile."""
import argparse
from hashlib import sha256
import json
from html import escape
import os
import re
from pathlib import Path
import subprocess
import sys
import tempfile
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

import yaml

ROOT = Path(__file__).resolve().parent
CODE = ("*.py", "README.md", "clauses/*.yaml", "practices/*.yaml", "scope/*.yaml", "go/*.yaml",
        "language/*.yaml", "site/*.js", "site/*.css", "site/*.html", "site/*.mjs", ".seikika/seikika.yaml")
DATA = ("reviews.json", "portfolio.json", "inputs.json", "signals.json", "snapshots/*.json", "snapshots/failed/*.json")


def sources(profile):
    for root, patterns in ((ROOT, CODE), (profile, DATA)):
        for pattern in patterns:
            for path in sorted(root.glob(pattern)):
                if path.resolve() != path or not path.is_file():
                    raise ValueError("Expected regular local files")
                yield path.relative_to(root), path.read_bytes()
    for name in ("reference.py", "LICENSE", "requirements.txt"):
        if name == "reference.py" and (ROOT/name).is_file():
            continue
        local = ROOT/name
        yield Path(name), (local if local.exists() else ROOT.parents[1]/"openclausespec"/name).read_bytes()


def bundle(dest):
    with ZipFile(dest, "w") as kit:
        for path, raw in sources(ROOT):
            kit.writestr(ZipInfo(path.as_posix()), raw, compress_type=ZIP_DEFLATED)
    digest = sha256(dest.read_bytes()).hexdigest()
    dest.with_suffix(".sha256").write_text(f"{digest}  {dest.name}\n")


def stage(profile, out):
    config = json.loads((profile/"portfolio.json").read_bytes())
    if not isinstance(config["title"], str) or not config["title"].strip():
        raise ValueError("A portfolio title is required")
    for name, raw in sources(profile):
        path = out/name
        path.parent.mkdir(parents=True, exist_ok=True)
        if name.name == "seikika.yaml":
            portal = yaml.safe_load(raw)
            portal["portal"]["title"] = config["title"]
            raw = yaml.safe_dump(portal, sort_keys=False).encode()
        with path.open("xb") as output:
            output.write(raw)


def run(profile, out=None, test=False):
    with tempfile.TemporaryDirectory() as folder:
        home = Path(folder)
        stage(profile, home)
        if out:
            subprocess.run([sys.executable, "-B", "build.py", str(out)], cwd=home, check=True)
        if test:
            subprocess.run([sys.executable, "-B", "test_portal.py"], cwd=home, check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", type=Path, nargs="+")
    parser.add_argument("--out", type=Path)
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if not args.test and not args.out:
        parser.error("Supply --out or --test")
    profiles = {}
    for i,directory in enumerate(args.profile):
        key = directory.name.removesuffix("-portfolio") if i else "."
        if i and (not re.fullmatch("[a-z][a-z0-9-]*",key) or key in profiles or key in {"report", "clauses"}):
            parser.error("Invalid or duplicate portfolio directory")
        profiles[key] = directory.resolve()
    for key,directory in profiles.items():
        run(directory, (args.out/key).resolve() if args.out else None, args.test)
    if args.out and len(profiles)>1:
        for key in profiles:
            items = []
            dest = args.out/key/"index.html"
            for other, directory in profiles.items():
                title = escape(json.loads((directory/"portfolio.json").read_bytes())["title"])
                href = os.path.relpath(args.out/other/"index.html", dest.parent)
                items.append(f"<b>{title}</b>" if key==other else f'<a href="{href}">{title}</a>')
            switch = '<div class="collection"><div class="wrap">'+"".join(items)+"</div></div>"
            dest.write_text(dest.read_text().replace("<header>",switch+"<header>"))
