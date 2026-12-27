#!/usr/bin/env python3
"""The daily-use benchmark's data: one synthetic engineering org, evolved over four weekly
snapshots, written for both arms (catalog.yaml for Backstage, catalog.ndjson for Seikika).

Deterministic: the same output directory always gets the same bytes. Each week is a *full*
snapshot, because both products ingest a whole catalog at a time; the week-to-week diffs are the
lifecycle events a real org lives through:

  week0  baseline: teams, people, systems, components (owner / system / lifecycle)
  week1  reorg:    team g11 is dissolved; its systems and most components move to g3 and g7, and its
                   people move to g3. One component (c59) is left pointing at the dissolved team on
                   purpose, so owner-integrity checks have a real orphan to find.
  week2  churn:    a new squad (g2) ships 10 components in a new system s8; 8 components retire
                   (deleted outright) and 6 more are marked deprecated.
  week3  access:   six people change teams (p0..p5 -> g5); c59's dangling owner is repaired to g7.

Ground truth for every task is computed from these same snapshots by dailyuse_truth.py, so the
grader never trusts either product to describe itself."""
import json
import sys
from pathlib import Path

# Baseline org. Small enough that every answer is checkable by hand, large enough that a wrong
# listing is visible.
GROUPS0 = 12          # g0..g11
USERS0 = 48           # p0..p47, four to a team
SYSTEMS0 = 8          # s0..s7
COMPONENTS0 = 60      # c0..c59
LIFECYCLES = ["experimental", "production", "deprecated"]


def baseline():
    """week0 as plain dicts: {groups, users:{name:[teams]}, systems:{name:owner},
    components:{name:{owner,system,lifecycle}}}."""
    groups = [f"g{g}" for g in range(GROUPS0)]
    users = {f"p{u}": [f"g{u % GROUPS0}"] for u in range(USERS0)}
    systems = {f"s{s}": f"g{s % GROUPS0}" for s in range(SYSTEMS0)}
    components = {}
    for c in range(COMPONENTS0):
        components[f"c{c}"] = {"owner": f"g{c % GROUPS0}", "system": f"s{c % SYSTEMS0}",
                               "lifecycle": LIFECYCLES[c % 3]}
    return {"groups": groups, "users": users, "systems": systems, "components": components}


def week1(org):
    """Reorg: dissolve g11. Its systems/components move to g3 and g7, its people to g3. c9 is left
    pointing at the now-gone g11 on purpose (a real orphan)."""
    org = clone(org)
    org["groups"] = [g for g in org["groups"] if g != "g11"]
    for u, teams in org["users"].items():
        org["users"][u] = ["g3" if t == "g11" else t for t in teams]
    for s, owner in list(org["systems"].items()):
        if owner == "g11":
            org["systems"][s] = "g3"
    moved = 0
    for c, data in org["components"].items():
        if data["owner"] == "g11" and c != "c59":
            data["owner"] = "g3" if moved % 2 == 0 else "g7"
            moved += 1
    # c59 keeps owner g11 -> orphaned; repaired in week3.
    return org


def week2(org):
    """Churn: new squad g2 ships c60..c69 in new system s8; retire (delete) c0..c7; deprecate
    c20,c23,c26,c29,c32,c35."""
    org = clone(org)
    org["systems"]["s8"] = "g2"
    for c in range(60, 70):
        org["components"][f"c{c}"] = {"owner": "g2", "system": "s8",
                                      "lifecycle": "experimental"}
    for c in range(8):
        org["components"].pop(f"c{c}", None)
    for c in (20, 23, 26, 29, 32, 35):
        if f"c{c}" in org["components"]:
            org["components"][f"c{c}"]["lifecycle"] = "deprecated"
    return org


def week3(org):
    """Access change: p0..p5 move to g5 (a new cross-cutting platform team). Repair c9's owner."""
    org = clone(org)
    for u in range(6):
        org["users"][f"p{u}"] = ["g5"]
    if "g5" not in org["groups"]:
        org["groups"].append("g5")  # g5 already exists in baseline; harmless guard
    if "c59" in org["components"]:
        org["components"]["c59"]["owner"] = "g7"
    return org


def clone(org):
    return {"groups": list(org["groups"]),
            "users": {u: list(t) for u, t in org["users"].items()},
            "systems": dict(org["systems"]),
            "components": {c: dict(d) for c, d in org["components"].items()}}


def write_week(org, out):
    """Write catalog.yaml (Backstage) and catalog.ndjson (Seikika) for one snapshot, plus org.json
    (the ground-truth source)."""
    out.mkdir(parents=True, exist_ok=True)
    # Membership as a list on the group (SCIM-native; Backstage derives hasMember from User.memberOf).
    members = {}
    for u, teams in org["users"].items():
        for t in teams:
            members.setdefault(t, []).append(u)
    docs, recs = [], []
    for g in org["groups"]:
        mem = sorted(members.get(g, []))
        docs.append({"apiVersion": "backstage.io/v1alpha1", "kind": "Group",
                     "metadata": {"name": g, "title": f"Team {g[1:]}"},
                     "spec": {"type": "team", "children": []}})
        recs.append({"kind": "group", "name": g, "title": f"Team {g[1:]}", "members": mem})
    for u, teams in org["users"].items():
        docs.append({"apiVersion": "backstage.io/v1alpha1", "kind": "User",
                     "metadata": {"name": u, "title": f"Person {u[1:]}"},
                     "spec": {"memberOf": [f"group:{t}" for t in teams]}})
        recs.append({"kind": "user", "name": u, "title": f"Person {u[1:]}",
                     "memberOf": teams})
    for s, owner in org["systems"].items():
        docs.append({"apiVersion": "backstage.io/v1alpha1", "kind": "System",
                     "metadata": {"name": s, "title": f"System {s[1:]}"},
                     "spec": {"owner": f"group:{owner}"}})
        recs.append({"kind": "system", "name": s, "title": f"System {s[1:]}", "owner": owner})
    for c, d in org["components"].items():
        docs.append({"apiVersion": "backstage.io/v1alpha1", "kind": "Component",
                     "metadata": {"name": c, "title": f"Service {c[1:]}"},
                     "spec": {"type": "service", "lifecycle": d["lifecycle"],
                              "owner": f"group:{d['owner']}", "system": d["system"]}})
        recs.append({"kind": "component", "name": c, "title": f"Service {c[1:]}",
                     "owner": d["owner"], "system": d["system"], "lifecycle": d["lifecycle"]})
    (out / "catalog.yaml").write_text("".join(f"---\n{json.dumps(d)}\n" for d in docs))
    with (out / "catalog.ndjson").open("w") as f:
        for r in recs:
            kind = r.pop("kind")
            f.write(json.dumps({"type": "record", "kind": kind,
                                "externalId": f"catalog:{kind}/{r['name']}", "data": r}) + "\n")
    (out / "org.json").write_text(json.dumps(org, indent=2) + "\n")
    return len(docs), len(org["components"])


def main():
    root = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/bc/catalogs/dailyuse")
    org = baseline()
    weeks = [org, week1(org), week2(week1(org)), week3(week2(week1(org)))]
    for i, wk in enumerate(weeks):
        n_docs, n_comp = write_week(wk, root / f"week{i}")
        print(f"week{i}: {n_docs} entities, {n_comp} components -> {root / f'week{i}'}")


if __name__ == "__main__":
    main()
