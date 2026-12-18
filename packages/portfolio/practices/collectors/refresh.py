"""Refresh an operator-reviewed roster of public GitHub repositories. Stop on API errors."""
import argparse
from datetime import date
import json
from pathlib import Path
import re
import subprocess
import time
from urllib.parse import quote


def api(path):
    result = subprocess.run(["gh", "api", "--hostname", "github.com", "repos/" + path],
                            capture_output=True, check=True, timeout=90)
    time.sleep(0.45)
    return json.loads(result.stdout)


def observe(repo, primary):
    if not re.fullmatch(r"[\w.-]+/[\w.-]+", repo) or {".", ".."}.intersection(repo.split("/")):
        raise ValueError("Invalid repository")
    meta = api(repo)
    if meta["private"] is not False or meta["full_name"].lower() != repo.lower():
        raise ValueError("Review repository identity " + repo)
    branch = meta["default_branch"]
    response = api(repo + "/branches/" + quote(branch, safe=""))
    status = (response.get("protection") or {}).get("required_status_checks") or {}
    contexts = status.get("contexts")
    head = response["commit"]
    facts = dict(sha=head["sha"], protected=response.get("protected"), archived=meta["archived"],
                 contexts=len(contexts) if isinstance(contexts, list) else None)
    if primary:
        facts.update(id=meta["id"], branch=branch, committed=head["commit"]["committer"]["date"][:10])
        tree = api(repo + "/git/trees/" + head["sha"] + "?recursive=1")
        files = [f["path"] for f in tree["tree"] if f.get("size", 0) > 0 and f["mode"] in ("100644", "100755")
                 and f["path"].lower() in ("security.md", ".github/security.md", "docs/security.md")]
        if files or tree["truncated"] is False:
            facts["security"] = files
    return facts


def refresh(rows):
    primaries = {r["repo"].lower() for r in rows if r.get("repo")}
    seen = {}

    def get(repo):
        key = repo.lower()
        if key not in seen:
            seen[key] = observe(repo, key in primaries)
        return seen[key]

    for row in rows:
        item = {k: row[k] for k in ("name", "repo", "stage", "lfx_slug", "clomonitor_name") if k in row}
        if row.get("repo"):
            facts = get(row["repo"])
            if row.get("id") and row["id"] != facts["id"]:
                raise ValueError("Repository was replaced " + row["repo"])
            item.update(facts)
        item["clo"] = []
        for repo, *_, role in row["clo"]:
            f = get(repo)
            item["clo"].append([repo, f["sha"], f["protected"], f["contexts"], f["archived"], role])
        yield item


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("roster", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    data = list(refresh(json.loads(args.roster.read_text())["projects"]))
    with args.output.open("x") as file:
        json.dump(dict(observed=str(date.today()), projects=data), file)
