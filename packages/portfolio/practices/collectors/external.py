"""Bind an operator's additional native scorecards to one repository and dated evidence."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

import yaml
from .refresh import api


def definitions(root, projects):
    path = root/"external.yaml"
    if not path.exists():
        return {}
    roster = {p["repo"].lower(): p for p in projects if p.get("repo")}
    result = {}
    for entry in yaml.safe_load(path.read_text()):
        if set(entry) != {"repository", "id", "file", "lines", "scorecards"}:
            raise ValueError("Only external source observations and scorecards are accepted")
        key = entry["repository"]
        project = roster.get(key)
        if (key in result or not re.fullmatch(r"[a-z0-9-]+/[a-z0-9_.-]+", key)
                or type(entry["id"]) is not int or entry["id"] <= 0
                or not project or type(project.get("id")) is not int or project["id"] != entry["id"]
                or not re.fullmatch("[0-9a-f]{40}", project["sha"])):
            raise ValueError("Unknown, duplicate or transferred external repository")
        if any(not re.fullmatch("[a-zA-Z0-9_.-]+", part) or part in {".", ".."}
               for part in entry["file"].split("/")):
            raise ValueError("Unsafe external path")
        if not entry["lines"] or not all(re.fullmatch("[a-z][a-z0-9-]*", k) and isinstance(v, str) and v.strip()
                                         for k, v in entry["lines"].items()):
            raise ValueError("Expected named source lines")
        if not entry["scorecards"] or any(c["kind"] != "Repository" or not c["name"].startswith("external-")
                                          for c in entry["scorecards"]):
            raise ValueError("Only additional repository scorecards are allowed")
        result[key] = dict(entry, sha=project["sha"])
    return result


def collect(entry, raw):
    """Capture line numbers only. Never execute, publish or interpret upstream source."""
    lines = [line.strip() for line in raw.decode("utf-8").splitlines()]
    return dict(definition=sha256(json.dumps(entry, sort_keys=True).encode()).hexdigest(),
                revision=entry["sha"], fileDigest=sha256(raw).hexdigest(),
                matches={k: lines.index(v)+1 for k, v in entry["lines"].items() if v in lines})


def bind(root, projects):
    entries = definitions(root, projects)
    path = root/"receipts.json"
    saved = json.loads(path.read_text()) if path.exists() else {}
    if entries.keys() != saved.keys():
        raise ValueError("External evidence and definitions differ")
    result = {}
    for key, entry in entries.items():
        receipt = saved[key]
        matches = receipt["matches"]
        if (receipt["definition"] != sha256(json.dumps(entry, sort_keys=True).encode()).hexdigest()
                or receipt["revision"] != entry["sha"] or not re.fullmatch("[0-9a-f]{64}", receipt["fileDigest"])
                or not matches.keys() <= entry["lines"].keys()
                or not all(type(n) is int and n > 0 for n in matches.values())):
            raise ValueError("Stale or malformed external receipt for "+key)
        base = f"https://github.com/{key}/blob/{entry['sha']}/{entry['file']}"
        result[key] = (entry["scorecards"], dict(signals=sorted(matches),
                      citations=[base+"#L"+str(matches[k]) for k in sorted(matches)],
                      fileDigest=receipt["fileDigest"]))
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", type=Path)
    root = parser.parse_args().profile
    entries = definitions(root, json.loads((root/"inputs.json").read_text())["projects"])
    results = {}
    for key, entry in entries.items():
        meta = api(key)
        if meta.get("private") is not False or meta["id"] != entry["id"] or meta["full_name"].lower() != key:
            raise ValueError("Review repository visibility and identity before collecting")
        url = f"repos/{key}/contents/{entry['file']}?ref={entry['sha']}"
        raw = subprocess.check_output(["gh", "api", "-H", "Accept: application/vnd.github.raw+json", url])
        results[key] = collect(entry, raw)
    print(json.dumps(results, indent=2, sort_keys=True))
