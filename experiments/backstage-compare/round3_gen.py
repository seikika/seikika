#!/usr/bin/env python3
"""Round-3 fair-setup catalog: one org model emitted as BOTH a Backstage catalog
(catalog-info.yaml per component + org/org.yaml) and a Seikika ingest ndjson, so the
per-user access / browser / change tasks run on identical data across both products.

Users carry the sign-in rig's idp emails (spec.profile.email), so a real OIDC sign-in maps
to a User entity. `mallory` is intentionally left out of the catalog (an authenticated outsider).

    python3 round3_gen.py OUTDIR      # writes OUTDIR/repos/... , OUTDIR/seikika.ndjson, OUTDIR/org.json
"""
import io
import json
import sys
from pathlib import Path

OUT = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/bc/r3")

# 3 teams, 4 people each (12 of the 13 idp users; mallory is the outsider, left out).
TEAMS = {
    "platform": ["ada", "barbara", "dennis", "donald"],
    "payments": ["edsger", "frances", "grace", "hedy"],
    "identity": ["ken", "linus", "margaret", "radia"],
}
EMAIL = {u: f"{u}@acme.example" for team in TEAMS.values() for u in team}
SYSTEM_OF = {"platform": "core", "payments": "billing", "identity": "core"}
LIFECYCLES = ["production", "experimental", "deprecated"]

# 3 components per team; component -> (owner team, system, lifecycle)
components = {}
for team in TEAMS:
    for i in range(3):
        name = f"{team}-svc-{i+1}"
        components[name] = {
            "owner": team,
            "system": SYSTEM_OF[team],
            "lifecycle": LIFECYCLES[i % 3],
        }

systems = sorted({c["system"] for c in components.values()})

# ---- truth model ----
org = {
    "teams": {t: {"members": m} for t, m in TEAMS.items()},
    "users": {u: {"email": EMAIL[u], "team": t} for t, m in TEAMS.items() for u in m},
    "systems": systems,
    "components": components,
    "outsider_user": "mallory",  # authenticates, no entity
}
(OUT).mkdir(parents=True, exist_ok=True)
(OUT / "org.json").write_text(json.dumps(org, indent=1))

# ---- Backstage catalog ----
repos = OUT / "repos"
for d in list(repos.glob("*")):
    pass  # keep it simple; caller cleans OUTDIR if needed
(repos / "org").mkdir(parents=True, exist_ok=True)

org_docs = []
for t, members in TEAMS.items():
    org_docs.append({
        "apiVersion": "backstage.io/v1alpha1", "kind": "Group",
        "metadata": {"name": t},
        "spec": {"type": "team", "children": [], "profile": {"displayName": t.title()}},
    })
for t, members in TEAMS.items():
    for u in members:
        org_docs.append({
            "apiVersion": "backstage.io/v1alpha1", "kind": "User",
            "metadata": {"name": u},
            "spec": {"memberOf": [t], "profile": {"displayName": u.title(), "email": EMAIL[u]}},
        })
def dump_yaml_docs(docs):
    # minimal multi-doc YAML writer (no external deps)
    def emit(v, ind):
        s = io.StringIO()
        if isinstance(v, dict):
            for k, vv in v.items():
                if isinstance(vv, (dict, list)) and vv:
                    s.write(f"{'  '*ind}{k}:\n{emit(vv, ind+1)}")
                else:
                    s.write(f"{'  '*ind}{k}: {json.dumps(vv)}\n")
        elif isinstance(v, list):
            for it in v:
                if isinstance(it, dict):
                    inner = emit(it, ind+1)
                    first = inner[(ind+1)*2:]  # strip first indent for the dash line
                    s.write(f"{'  '*ind}- {first.lstrip()}")
                else:
                    s.write(f"{'  '*ind}- {json.dumps(it)}\n")
        return s.getvalue()
    return "\n---\n".join(emit(d, 0) for d in docs)

(repos / "org" / "org.yaml").write_text(dump_yaml_docs(org_docs))

for name, c in components.items():
    (repos / name).mkdir(parents=True, exist_ok=True)
    doc = {
        "apiVersion": "backstage.io/v1alpha1", "kind": "Component",
        "metadata": {"name": name, "description": f"{name} service"},
        "spec": {"type": "service", "lifecycle": c["lifecycle"],
                 "owner": f"group:{c['owner']}", "system": c["system"]},
    }
    (repos / name / "catalog-info.yaml").write_text(dump_yaml_docs([doc]))

# ---- Seikika ingest ndjson (connector protocol: type=record, lowercase kind, bare-name refs) ----
def rec(kind, name, data):
    return {"type": "record", "kind": kind, "externalId": f"catalog:{kind}/{name}",
            "data": {"name": name, **data}}

records = []
for t, members in TEAMS.items():
    records.append(rec("group", t, {"title": t.title(), "members": list(members)}))
for t, members in TEAMS.items():
    for u in members:
        records.append(rec("user", u, {"title": u.title(), "memberOf": [t], "email": EMAIL[u]}))
for s in systems:
    # pick any team on this system as its owner (first component's owner)
    owner = next(c["owner"] for c in components.values() if c["system"] == s)
    records.append(rec("system", s, {"title": s.title(), "owner": owner}))
for name, c in components.items():
    records.append(rec("component", name, {"title": name, "owner": c["owner"],
                                            "system": c["system"], "lifecycle": c["lifecycle"]}))
(OUT / "seikika.ndjson").write_text("\n".join(json.dumps(r) for r in records) + "\n")

print(f"teams={len(TEAMS)} users={len(EMAIL)} systems={len(systems)} components={len(components)}")
print(f"wrote {repos}/ (Backstage), {OUT}/seikika.ndjson, {OUT}/org.json")
