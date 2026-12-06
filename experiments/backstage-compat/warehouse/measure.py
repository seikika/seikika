#!/usr/bin/env python3
"""How much each layer of federation multiplies data today, and what a shared content-addressed
warehouse stores instead (docs/design/backstage-compatibility.md §5).

Usage: measure.py <work-dir> <out.json> [--fanout 3] [--depths 1,2,3] [--services 50]

For each depth it builds a tree of real portals: leaves with K services from fixtures, and parents
that read their children's publications through federation.reportSources (path, public), the way
a CI-built parent stages them. `seikika report -o web` runs bottom-up, so every parent's
publication nests its children's as Seikika composes them today. Then:

- nested: the bytes every portal holds, its own publication with its subtree inside it;
- warehouse: the same publications written to one content-addressed store (cas.py);
- change: one service's coverage changes in one leaf, the path to the root is rebuilt, and each
  side counts what a reader that held the old tree must fetch;
- round trip: every publication read back from the warehouse equals the bytes Seikika wrote;
- grants: a grandparent can read what its parent published, and cannot read a child view that
  was granted only to the child's own admins, even knowing its hash.
"""
import json
import shutil
import subprocess
import sys
from pathlib import Path

from cas import REF, Refused, Warehouse, canonical

HERE = Path(__file__).resolve().parent
SEIKIKA = HERE.parents[2] / "target" / "debug" / "seikika"
CATALOG = HERE.parents[2] / "examples" / "federated-storage" / "shared" / "catalog.yaml"


def arg(name, default):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default


def portal(dir: Path, name: str, team: str, services: int, children: list[str], coverage=None):
    (dir / "fixtures").mkdir(parents=True, exist_ok=True)
    manifest = {"apiVersion": "seikika.com/v1alpha1",
                "portal": {"name": name, "title": name, "owner": f"group:{team}", "seikika": "0.5"},
                "include": ["catalog.yaml"]}
    shutil.copy(CATALOG, dir / "catalog.yaml")
    if children:
        manifest["federation"] = {"reportSources": {
            c: {"title": c, "path": f"{c}/web/report.json", "audience": "public"} for c in children}}
    (dir / "seikika.yaml").write_text(json.dumps(manifest, indent=1))
    with (dir / "fixtures" / "gitlab.ndjson").open("w") as f:
        for i in range(services):
            cov = (coverage or {}).get(i, 40 + (i * 7) % 60)
            f.write(json.dumps({"type": "record", "kind": "project",
                                "externalId": f"gitlab:{name}/svc{i}",
                                "data": {"path": f"{name}/svc{i}", "team": team,
                                         "restricted": False, "coverage": cov}}) + "\n")
    (dir / "fixtures" / "idp.ndjson").write_text(json.dumps(
        {"type": "record", "kind": "group", "externalId": f"idp:{team}",
         "data": {"slug": team, "title": team, "members": [f"{team}-lead"]}}) + "\n")


def report(dir: Path) -> dict:
    subprocess.run([str(SEIKIKA), "report", str(dir), "--fixtures", "-o", "web", "--out",
                    str(dir / "web")], check=True, capture_output=True)
    return json.loads((dir / "web" / "report.json").read_text())


def build(root: Path, fanout: int, depth: int, services: int) -> dict:
    """Write the tree; return {path: (dir, level)} with the root at level 0."""
    nodes = {}

    def make(dir: Path, name: str, level: int):
        kids = [f"{name}-{i}" for i in range(fanout)] if level < depth else []
        own = services if not kids else 3  # parents own a few services of their own
        portal(dir, name, name, own, kids)
        nodes[name] = (dir, level)
        for k in kids:
            make(dir / k, k, level + 1)

    make(root, "c", 0)
    return nodes


def run_depth(work: Path, fanout: int, depth: int, services: int) -> dict:
    root = work / f"d{depth}"
    shutil.rmtree(root, ignore_errors=True)
    root.mkdir(parents=True)
    nodes = build(root, fanout, depth, services)
    order = sorted(nodes, key=lambda n: -nodes[n][1])  # leaves first
    pubs = {n: report(nodes[n][0]) for n in order}

    nested = sum(len(canonical(p)) for p in pubs.values())
    leaves = [n for n in nodes if nodes[n][1] == depth]
    leaf_bytes = sum(len(canonical(pubs[n])) for n in leaves)
    wh = Warehouse()
    for n in order:
        wh.publish(n, pubs[n], "e1", 1)
    stored = wh.stored_bytes()

    # Every publication reads back exactly.
    for n in order:
        wh.grant(f"reader:{n}", wh.root(n), by=n)
        assert wh.read(f"reader:{n}", wh.root(n)) == json.loads(canonical(pubs[n])), n

    # One service's coverage changes in one leaf; rebuild the path to the root.
    leaf = sorted(leaves)[0]
    path = [leaf]
    while nodes[path[-1]][1] > 0:
        path.append(path[-1].rsplit("-", 1)[0])
    dir_, _ = nodes[leaf]
    portal(dir_, leaf, leaf, services, [], coverage={0: 99})
    nested_change, wh_change = 0, 0
    for n in path:
        pubs[n] = report(nodes[n][0])
        nested_change += len(canonical(pubs[n]))  # a changed publication is re-read whole
        before = wh.stored_bytes()
        wh.publish(n, pubs[n], "e1", 2)
        wh_change += wh.stored_bytes() - before

    return {"depth": depth, "fanout": fanout, "servicesPerLeaf": services, "portals": len(nodes),
            "leafBytes": leaf_bytes, "nestedBytes": nested, "warehouseBytes": stored,
            "nestedMultiplier": round(nested / leaf_bytes, 2),
            "warehouseMultiplier": round(stored / leaf_bytes, 2),
            "changeNestedBytes": nested_change, "changeWarehouseBytes": wh_change,
            "changeHops": len(path) - 1}


def grants(work: Path) -> dict:
    """Effective visibility through the warehouse: child ceiling, then parent audience."""
    wh = Warehouse()
    public = json.loads((work / "d2" / "c-0" / "c-0-0" / "web" / "report.json").read_text())
    admin = json.loads(canonical(public))
    admin["entities"]["service:c-0-0/secret"] = {"kind": "Service", "restricted": True,
                                                  "title": "Restricted service " + "x" * 300}
    child_public = wh.publish("c-0-0@division", public, "e1", 1)["root"]
    child_admin = wh.publish("c-0-0@admins", admin, "e1", 1)["root"]
    wh.grant("c-0", child_public, by="c-0-0@division")  # the child's ceiling for the division's reader
    # The division can only reference what it can read, and it publishes to the company.
    try:
        wh.publish("c-0", {"portal": "c-0", "children": {"c-0-0": {REF: child_admin}}}, "e1", 1)
        out = {"divisionCanLaunderAdminView": True}
    except Refused:
        out = {"divisionCanLaunderAdminView": False}
    division = {"portal": "c-0", "children": {"c-0-0": {REF: child_public}}}
    div_root = wh.publish("c-0", division, "e1", 1)["root"]
    wh.grant("company", div_root, by="c-0")
    try:
        wh.read("company", div_root)
        out["companyReadsDivision"] = True
    except Refused:
        out["companyReadsDivision"] = False
    secret = wh.root("c-0-0@admins")
    try:
        wh.read("company", secret)
        out["companyReadsChildAdminView"] = True
    except Refused:
        out["companyReadsChildAdminView"] = False
    try:
        wh.publish("c-0", division, "e1", 0)
        out["rewindRefused"] = False
    except Refused:
        out["rewindRefused"] = True
    try:
        wh.publish("c-0", {**division, "note": "other content"}, "e1", 1)
        out["sameVersionOtherContentRefused"] = False
    except Refused:
        out["sameVersionOtherContentRefused"] = True
    try:
        wh.grant("c-0-0@division", secret, by="c-0")
        out["grantByNonOwnerRefused"] = False
    except Refused:
        out["grantByNonOwnerRefused"] = True
    schema = {"portal": "s", "definition": {"$ref": "#/defs/x"}, "pad": "y" * 300}
    wh.publish("s", schema, "e1", 1)
    wh.grant("reader:s", wh.root("s"), by="s")
    out["jsonSchemaRefRoundTrips"] = wh.read("reader:s", wh.root("s")) == schema
    out["adminViewExtraBytes"] = wh.stored_bytes() - len(canonical(public))
    out["adminViewBytes"] = len(canonical(admin))
    return out


def main():
    work, dest = Path(sys.argv[1]), Path(sys.argv[2])
    fanout = int(arg("--fanout", 3))
    services = int(arg("--services", 50))
    depths = [int(d) for d in arg("--depths", "1,2,3").split(",")]
    rows = [run_depth(work, fanout, d, services) for d in depths]
    print(f"{'depth':>5} {'portals':>7} {'leaf KB':>8} {'nested KB':>10} {'x':>6} "
          f"{'warehouse KB':>13} {'x':>6} {'change nested KB':>17} {'change wh KB':>13}")
    for r in rows:
        print(f"{r['depth']:>5} {r['portals']:>7} {r['leafBytes'] / 1e3:>8.0f} "
              f"{r['nestedBytes'] / 1e3:>10.0f} {r['nestedMultiplier']:>6} "
              f"{r['warehouseBytes'] / 1e3:>13.0f} {r['warehouseMultiplier']:>6} "
              f"{r['changeNestedBytes'] / 1e3:>17.0f} {r['changeWarehouseBytes'] / 1e3:>13.1f}")
    g = grants(work) if 2 in depths else {}
    print(json.dumps(g))
    dest.write_text(json.dumps({"rows": rows, "grants": g}, indent=2) + "\n")


if __name__ == "__main__":
    main()
