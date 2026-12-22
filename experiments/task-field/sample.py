"""Sample without reading tool labels. Usage: sample.py NEW_FOLDER [pinned.json]."""
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tomllib

import yaml

HERE = Path(__file__).resolve().parent
GUIDES = ["AGENTS.md", "CLAUDE.md", "GEMINI.md", ".github/copilot-instructions.md"]


def digest(root):
    result = hashlib.sha256()
    for path in sorted(f for f in root.rglob("*") if f.is_file()):
        result.update(path.relative_to(root).as_posix().encode() + b"\0")
        result.update(hashlib.sha256(path.read_bytes()).digest())
    return result.hexdigest()


def export(repo, sha, root):
    archive = root.parent / "archive.tar.gz"
    subprocess.run(["curl", "-fsSL", "--max-time", "80", "--retry", "2",
                    "--max-filesize", "50000000", "-o", archive,
                    f"https://codeload.github.com/{repo}/tar.gz/{sha}"], check=True)
    size = 0
    with tarfile.open(archive, "r|gz") as bundle:
        for item in bundle:
            path = Path(item.name)
            if not item.isfile() or item.size > 1048576:
                continue
            if path.is_absolute() or ".." in path.parts or len(path.parts) < 2:
                raise ValueError("unsafe")
            data = bundle.extractfile(item).read()
            if b"\0" in data:
                continue
            size += len(data)
            if size > 100000000:
                raise ValueError("large")
            dest = root.joinpath(*path.parts[1:])
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
    archive.unlink()


def spans(path):
    fence = False
    for line in path.read_text().splitlines():
        if line.lstrip().startswith(("```", "~~~")):
            fence = not fence
        elif fence:
            yield line
        else:
            yield from re.findall(r"`([^`]+)`", line)


def profile(root, lang):
    manifest = "package.json" if lang == "js" else "Cargo.toml"
    if not (root / manifest).exists():
        raise ValueError("no manifest")
    licenses = sorted(p.name for p in root.iterdir() if p.is_file() and
                      re.match(r"^(licen[sc]e|copying)([.-]|$)", p.name, re.I))
    if not licenses:
        raise ValueError("no license")
    names = {}
    for p in sorted(root.iterdir()):
        name = p.name.lower()
        if not p.is_file():
            continue
        if name == "package.json":
            names["npm"] = set(json.loads(p.read_text()).get("scripts", {}))
        if name in ("mise.toml", ".mise.toml"):
            names["mise"] = set(tomllib.loads(p.read_text()).get("tasks", {}))
        if name in ("makefile", "justfile", ".justfile"):
            names["make" if name == "makefile" else "just"] = set(
                re.findall(r"^([\w.-]+)(?: +[\w ='-]+)?:[^=]", p.read_text(), re.M))
        if name in ("taskfile.yml", "taskfile.yaml"):
            names["task"] = set(yaml.safe_load(p.read_text()).get("tasks", {}))
    for name in (".cargo/config", ".cargo/config.toml"):
        if (root / name).is_file():
            names["cargo"] = set(tomllib.loads((root / name).read_text()).get("alias", {}))
    ci = []
    for f in sorted((root / ".github/workflows").glob("*.y*ml")):
        for job, info in (yaml.safe_load(f.read_text()) or {}).get("jobs", {}).items():
            for i, step in enumerate(info.get("steps", [])):
                if step.get("run"):
                    ci.append((f.name + "#" + str(job) + "/" + str(i), str(step["run"])))
    if not ci:
        raise ValueError("no workflow run")
    docs = [(g, line) for g in GUIDES if (root / g).is_file() for line in spans(root / g)]
    pattern = r"(?<![\w/-])(pnpm|yarn|npm|bun|mise|make|just|task|cargo)\s+(?:(?:run|run-script|r)\s+)?([\w.:@/-]+)"
    hits = {}
    for role, sites in [("ci", ci), ("guide", docs)]:
        for loc, line in sites:
            for runner, name in re.findall(pattern, line):
                kind = "npm" if runner in ("pnpm", "npm", "yarn", "bun") else runner
                if name in names.get(kind, ()):
                    hits.setdefault(role, [loc, kind + ":" + name])
    return dict(stratum=len(hits), hits=hits, licenses=licenses, steps=len(ci),
                guides=[g for g in GUIDES if (root / g).is_file()])


def save(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n")


def main(dest, pins):
    dest.mkdir(parents=True)
    pool, chosen = [], []
    for line in (HERE / "pool.txt").read_text().splitlines():
        lang, repo = line.split()
        row = dict(repo=repo, lang=lang)
        if pins and repo not in pins:
            continue
        pool.append(row)
        root = dest / "trees" / repo
        root.parent.mkdir(parents=True, exist_ok=True)
        try:
            row["sha"] = pins[repo]["sha"] if pins else subprocess.check_output(
                ["git", "ls-remote", f"https://github.com/{repo}.git", "HEAD"],
                text=True, timeout=45).split()[0]
            export(repo, row["sha"], root)
            row.update(profile(root, lang))
            row["digest"] = digest(root)
            if pins and row != pins[repo]:
                raise RuntimeError("sample drift " + repo)
        except (ValueError, subprocess.SubprocessError, yaml.YAMLError, OSError, IndexError) as e:
            if pins:
                raise
            row["error"] = str(e)[:60] if type(e) is ValueError else type(e).__name__
            if root.exists():
                shutil.rmtree(root)
        print(repo, row.get("stratum", row.get("error")), flush=True)
        save(dest / "screen.json", pool)
        chosen = []
        for level in range(3):
            group = [r for r in pool if r.get("stratum") == level]
            first = [r for language in ("js", "rust")
                     for r in [x for x in group if x["lang"] == language][:3]]
            remaining = [r for r in group if r not in first]
            chosen += first + remaining[:6-len(first)]
        if len(chosen) == 18 and all(sum(r["lang"] == lang for r in chosen if
                                        r["stratum"] == n) == 3 for n in range(3)):
            break
    save(dest / "pins.json", chosen)


if __name__ == "__main__":
    main(Path(sys.argv[1]), {} if len(sys.argv) == 2 else
         {r["repo"]: r for r in json.loads(Path(sys.argv[2]).read_text())})
