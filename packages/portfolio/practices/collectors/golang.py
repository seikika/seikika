"""Detect declared Go practices in pinned public files. Never run repository code."""
import json
from pathlib import Path
import re
import subprocess
import sys
import time

import yaml

FILES = ["go.mod", "go.work", "Makefile", ".golangci.yml", ".golangci.yaml", ".golangci.toml",
         ".golangci.json", "Taskfile.yml", "Taskfile.yaml", "GNUmakefile"]


def collect(rows, cache):
    cache.mkdir(exist_ok=True, parents=True)
    rows = [r for r in rows if r.get("sha") and not (cache / r["sha"]).exists()]
    for i in range(0, len(rows), 3):
        batch = rows[i:i+3]
        queries = []
        for j, row in enumerate(batch):
            if not re.fullmatch(r"[\w.-]+/[\w.-]+", row["repo"]) or not re.fullmatch("[a-f0-9]{40}", row["sha"]):
                raise ValueError("Invalid repository or commit")
            owner, name = row["repo"].split("/")
            sha = row["sha"]
            files = " ".join(f'b{k}:object(expression:"{sha}:{f}"){{... on Blob{{text byteSize}}}}'
                             for k, f in enumerate(FILES))
            queries.append(f'r{j}:repository(owner:"{owner}",name:"{name}"){{isPrivate databaseId {files}'
                           f' head:object(oid:"{sha}"){{oid ... on Commit{{statusCheckRollup{{contexts(first:100)'
                           '{totalCount nodes{... on CheckRun{name conclusion detailsUrl}}}}}}'
                           f' flows:object(expression:"{sha}:.github/workflows")'
                           '{... on Tree{entries{name object{... on Blob{text byteSize}}}}}}')
        query = "query{" + " ".join(queries) + "}"
        proc = subprocess.run(["gh", "api", "--hostname", "github.com", "graphql", "-f", "query=" + query], capture_output=True, timeout=100, check=True)
        doc = json.loads(proc.stdout)
        if doc.get("errors"):
            raise RuntimeError(str(doc["errors"][0])[:220])
        for j, row in enumerate(batch):
            source = doc["data"][f"r{j}"]
            if (source and source["isPrivate"] is False and source["databaseId"] == row["id"]
                    and (source.get("head") or {}).get("oid") == row["sha"]):
                (cache / row["sha"]).write_text(json.dumps(source))
        print("Project sources", i+len(batch), flush=True)
        time.sleep(1)




# Deliberately small vocabulary. Detect invocations in recipes and run steps, not prose or tool installs.
GO = r"(?:go|\$\([Gg][Oo]\)|\$\{GO\})\s+"
TOOLS = {
    "test": GO + r"test\b", "race": GO + r"test\b[^#\n]*\s-race\b",
    "coverage": GO + r"test\b[^#\n]*\s-cover(?:mode|profile|pkg)?\b",
    "vet": GO + r"vet\b", "format": r"(?:gofmt|goimports|gofumpt)\b|" + GO + r"fmt\b",
    "tidy": GO + r"mod\s+tidy\b", "vuln": r"govulncheck\b", "static": r"staticcheck\b",
    "lint": r"(?:golangci-lint|\$\(GOLANGCI_LINT\))\s+run\b",
    "fuzz": GO + r"test\b[^#\n]*\s-fuzz(?:\s|=)",
}
ACTIONS = {"golangci/golangci-lint-action": "lint", "golang/govulncheck-action": "vuln",
           "dominikh/staticcheck-action": "static"}
JOBS = {"golangci-lint": "lint", "govulncheck": "vuln", "staticcheck": "static",
        "go vet": "vet", "go test": "test", "gofmt": "format"}


def commands(text, hits):
    for line in text.splitlines():
        code = line.split("#")[0].strip()
        for tool, command in TOOLS.items():
            if re.search(r"(?:^|&&|\|\||[;|])\s*[@+-]?(?:[\w]+=\S+\s+)*(?:[.$()/\w-]+/)?(?:" +
                         command + ")", code):
                hits.add(tool)


def inspect_file(name, text):
    hits = set()
    if name in ("Makefile", "GNUmakefile"):
        commands("\n".join(line for line in text.splitlines() if line.startswith("\t")), hits)
    elif name.startswith(".golangci."):
        if text.strip():
            hits.add("config")
    elif name.startswith(".github/"):
        try:
            jobs = (yaml.safe_load(text) or {}).get("jobs", {})
            for job in jobs.values():
                for step in job.get("steps", []):
                    commands(str(step.get("run", "")), hits)
                    action = str(step.get("uses", "")).split("@")[0].lower()
                    if action in ACTIONS:
                        hits.add(ACTIONS[action])
        except (yaml.YAMLError, AttributeError, TypeError, RecursionError):
            return None
    return hits


def inspect(row, source):
    if (source.get("databaseId") != row["id"] or source["head"]["oid"] != row["sha"]
            or source["isPrivate"] is not False):
        raise ValueError("Unverified Go source")
    files = {name: source[f"b{i}"] for i, name in enumerate(FILES)}
    if files["go.mod"] is None and files["go.work"] is None:
        return None
    root = "go.mod" if files["go.mod"] is not None else "go.work"
    version = re.search(r"(?m)^go[ \t]+(\d+\.\d+(?:\.\d+)?)\b", files[root].get("text") or "")
    for entry in (source.get("flows") or {}).get("entries", []):
        if entry["name"].endswith((".yaml", ".yml")):
            files[".github/workflows/" + entry["name"]] = entry["object"]
    paths, skipped = {}, []
    indirect = {}
    for name, blob in files.items():
        if blob is None or name.startswith("Taskfile"):
            continue
        text = blob.get("text")
        if name in ("Makefile", "GNUmakefile") and re.fullmatch(r"[\w.-]+(?:/[\w.-]+)+", text or ""):
            indirect[name] = text
            continue
        hits = inspect_file(name, text) if text is not None and blob["byteSize"] <= 300000 else None
        if hits is None:
            skipped.append(name)
        else:
            for tool in sorted(hits):
                paths.setdefault(tool, []).append(name)
    contexts = (source["head"].get("statusCheckRollup") or {}).get("contexts", {})
    checks = []
    for job in contexts.get("nodes", []):
        url = job.get("detailsUrl") or ""
        if not re.fullmatch(r"https://github\.com/[\w.-]+/[\w.-]+/actions/runs/\d+/job/\d+", url):
            continue
        for label, tool in JOBS.items():
            if re.search(r"\b" + label + r"\b", job.get("name", "").lower()):
                checks.append([tool, job.get("conclusion") or "PENDING", url])
                break
    return dict(root=root, indirect=indirect, version=version[1] if version else None, paths=paths, skipped=skipped, jobs=checks,
                truncated=contexts.get("totalCount", 0) > 100)


def attach(rows, cache):
    for r in rows:
        r.pop("go", None)
        r.pop("goScanned", None)
        if r.get("sha") and (cache / r["sha"]).is_file():
            result = inspect(r, json.loads((cache / r["sha"]).read_text()))
            r["goScanned"] = True
            if result:
                r["go"] = result

if __name__ == "__main__":
    collect(json.loads(Path(sys.argv[1]).read_text())["projects"], Path(sys.argv[2]))
