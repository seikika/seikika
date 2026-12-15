"""Read bounded, commit-pinned public source evidence. Never evaluate surveyed code."""
from datetime import date, timedelta
import json
from pathlib import Path
import re
import subprocess
import time

MANIFESTS = {
    "go": ["go.mod", "go.work"],
    "rust": ["Cargo.toml"],
    "js": ["package.json"],
    "python": ["pyproject.toml", "setup.cfg", "setup.py", "requirements.txt"],
}
ROOTS = [p for files in MANIFESTS.values() for p in files]
EXTRA = ["Cargo.toml", "package.json", "pyproject.toml", "setup.cfg", "setup.py", "requirements.txt",
         "Justfile", "justfile", "tox.ini", "noxfile.py", "pytest.ini", "ruff.toml", ".ruff.toml",
         "tsconfig.json", "eslint.config.js", "eslint.config.mjs", "biome.json", "rustfmt.toml"]
HIST = ROOTS + ["Makefile", "GNUmakefile", ".golangci.yml", ".golangci.yaml", ".golangci.toml", ".golangci.json"]


def dates(day):
    return [str(date.fromisoformat(day) - timedelta(days=90 * i)) for i in (3, 2, 1)]


def query(text):
    proc = subprocess.run(["gh", "api", "--hostname", "github.com", "graphql", "-f", "query=query{" + text + "}"],
                          capture_output=True, timeout=100, check=True)
    doc = json.loads(proc.stdout)
    if doc.get("errors"):
        raise RuntimeError("Incomplete source query")
    return doc["data"]


def blob_queries(sha, names):
    return " ".join(f'b{i}:object(expression:{json.dumps(sha+":"+name)}){{... on Blob{{byteSize text}}}}'
                    for i, name in enumerate(names))


def collect(rows, cache, day):
    cache.mkdir(parents=True, exist_ok=True)
    cutoffs = dates(day)
    for phase in ("heads", "past"):
        todo = []
        for r in rows:
            if not r.get("sha"):
                continue
            if not re.fullmatch(r"[\w.-]+/[\w.-]+", r["repo"]) or not re.fullmatch("[a-f0-9]{40}", r["sha"]):
                raise ValueError("Invalid public reference")
            dest = cache / (r["sha"] + "-" + day)
            targets = [r["sha"]] if phase == "heads" else json.loads(dest.read_text())["commits"]
            for sha in dict.fromkeys(targets):
                if not sha:
                    continue
                path = dest if phase == "heads" else cache / sha
                if not path.exists():
                    todo.append((r, sha, path))
        size = 5 if phase == "heads" else 4
        for start in range(0, len(todo), size):
            batch = todo[start:start+size]
            terms = []
            for j, (r, sha, _) in enumerate(batch):
                owner, repo = r["repo"].split("/")
                payload = blob_queries(sha, EXTRA if phase == "heads" else HIST)
                if phase == "heads":
                    cuts = " ".join(f'w{k}:history(first:1,until:"{day}T00:00:00Z"){{nodes{{oid committedDate}}}}'
                                    for k, day in enumerate(cutoffs))
                    payload += f' anchor:object(oid:"{sha}"){{oid ... on Commit{{{cuts}}}}}'
                else:
                    payload += (f' anchor:object(oid:"{sha}"){{oid}} flows:object(expression:"{sha}:.github/workflows")'
                                '{... on Tree{entries{name object{... on Blob{text byteSize}}}}}')
                terms.append(f'r{j}:repository(owner:"{owner}",name:"{repo}"){{databaseId isPrivate {payload}}}')
            data = query(" ".join(terms))
            for j, (r, sha, path) in enumerate(batch):
                record = data[f"r{j}"]
                if record["isPrivate"] is not False or record["databaseId"] != r["id"] or record["anchor"]["oid"] != sha:
                    raise ValueError("Unverified project or revision")
                if phase == "heads":
                    record["commits"] = [(record["anchor"][f"w{k}"]["nodes"] or [{}])[0].get("oid") for k in range(3)]
                path.write_text(json.dumps(record))
            print(phase, start+len(batch), "of", len(todo), flush=True)
            time.sleep(0.6)


if __name__ == "__main__":
    import sys
    data = json.loads(Path(sys.argv[1]).read_text())
    collect(data["projects"], Path(sys.argv[2]), data["observed"])
