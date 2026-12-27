#!/usr/bin/env python3
"""Lay out the two starting points from one organization's public files.

    build_catalog.py RAW OUT

RAW has a directory per repository with its catalog-info.yaml, CODEOWNERS and README.md, as published.
OUT gets, for each start, the repositories, the truth the grader compares with, and the edit it makes:

    files    every repository with a catalog-info.yaml, and org/org.yaml with made-up people in the real teams
    plain    repositories without catalog files (or, if every one has them, all without theirs), and teams.json with made-up people in the real teams

Two things are taken out of the descriptors because Backstage cannot serve them from the files alone:
an empty `links:`, which makes it reject the entity, and Location entities, which point at GitHub.
"""

import collections
import json
import pathlib
import re
import shutil
import sys

import yaml

KINDS = ["API", "Component", "Domain", "Group", "Resource", "System", "User"]
PEOPLE = "ada grace linus margaret dennis barbara ken frances donald radia edsger hedy".split()
PLAIN_REPOSITORIES = 20


def bare(reference):
    return re.split(r"[:/]", reference.lower())[-1]


def descriptors(text):
    """The file with the two things above taken out."""
    kept = [d for d in re.split(r"(?m)^---.*$", text) if not re.search(r"(?m)^kind: Location", d)]
    return re.sub(r"(?m)^  links: null\n", "", "\n---\n".join(d for d in kept if d.strip()))


def codeowner(repo):
    """The first team on the last line for `*`, when that line starts with a team."""
    for name in (".github/CODEOWNERS", "CODEOWNERS"):
        if (repo / name).exists():
            lines = [line.split() for line in (repo / name).read_text().splitlines() if re.match(r"\*\s", line)]
            if lines and len(lines[-1]) > 1 and "/" in lines[-1][1]:
                return bare(lines[-1][1])
    return None


def members(teams):
    """Two people in each team, the same way for the same teams."""
    of = collections.defaultdict(set)
    for i, team in enumerate(sorted(teams)):
        for person in (PEOPLE[i % 12], PEOPLE[(i + 5) % 12]):
            of[person].add(team)
    return {person: sorted(teams) for person, teams in sorted(of.items())}


def truth_of(teams, components):
    people = members(teams)
    return {**components, **{f"group:{t}": {} for t in teams}, **{f"user:{p}": {"memberOf": t} for p, t in people.items()}}


def write(path, value):
    path.write_text(json.dumps(value, indent=1, sort_keys=True))


def entity(kind, name, spec):
    return {"apiVersion": "backstage.io/v1alpha1", "kind": kind, "metadata": {"name": name}, "spec": spec}


def files(repos, out):
    truth, single = {}, []
    for repo in repos:
        if not (repo / "catalog-info.yaml").exists():
            continue
        target = out / "files" / repo.name
        shutil.copytree(repo, target)
        text = descriptors((repo / "catalog-info.yaml").read_text())
        (target / "catalog-info.yaml").write_text(text)
        docs = [d for d in yaml.safe_load_all(text) if d and d["kind"] in KINDS]
        for d in docs:
            component = {"owner": bare(d["spec"]["owner"]), "lifecycle": d["spec"].get("lifecycle")}
            truth[f"{d['kind']}:{d['metadata']['name']}".lower()] = component if d["kind"] == "Component" else {}
        if len(docs) == 1 and text.count(docs[0]["spec"]["owner"]) == 1:
            single.append((repo.name, docs[0]))
    teams = {v["owner"] for v in truth.values() if v}
    org = [entity("Group", t, {"type": "team", "children": []}) for t in sorted(teams)]
    org += [entity("User", p, {"profile": {"displayName": p.title(), "email": f"{p}@acme.example"}, "memberOf": t})
            for p, t in members(teams).items()]
    (out / "files/org").mkdir()
    (out / "files/org/org.yaml").write_text(yaml.safe_dump_all(org, sort_keys=False))
    write(out / "files.truth.json", truth_of(teams, truth))
    repo, doc = single[0]
    owner = doc["spec"]["owner"]
    other = next(t for t in sorted(teams) if t != bare(owner))
    write(out / "files.edit.json", {"file": f"{repo}/catalog-info.yaml", "component": doc["metadata"]["name"].lower(),
                                    "from": owner, "to": f"group:{other}"})


def plain(repos, out):
    bare_repos = [r for r in repos if not (r / "catalog-info.yaml").exists()] or repos
    owned = {r: codeowner(r) for r in bare_repos if (r / "README.md").exists()}
    owned = dict([(r, t) for r, t in owned.items() if t][:PLAIN_REPOSITORIES])
    for repo in owned:
        shutil.copytree(repo, out / "plain" / repo.name, ignore=shutil.ignore_patterns("catalog-info.yaml"))
    teams = set(owned.values())
    listed = [{"name": t, "members": [f"{p}@acme.example" for p, ts in members(teams).items() if t in ts]}
              for t in sorted(teams)]
    write(out / "plain.teams.json", {"teams": listed})
    write(out / "plain.truth.json", truth_of(teams, {f"component:{r.name.lower()}": {"owner": t} for r, t in owned.items()}))


def main():
    raw, out = map(pathlib.Path, sys.argv[1:])
    out.mkdir(parents=True)
    repos = sorted(r for r in raw.iterdir() if r.is_dir())
    files(repos, out)
    plain(repos, out)
    write(out / "users.json", {f"{p}@acme.example": {"password": "acme-pass", "name": p.title()} for p in [*PEOPLE, "mallory"]})
    for start in ("files", "plain"):
        kinds = collections.Counter(k.split(":")[0] for k in json.loads((out / f"{start}.truth.json").read_text()))
        print(start, len(list((out / start).iterdir())), "directories", dict(kinds))


if __name__ == "__main__":
    main()
