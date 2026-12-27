#!/usr/bin/env python3
"""Two instances of one arm on one database: does the second one serve the same catalog, how long
after the first, and does it carry on when the first is killed? Prints one JSON object.
Usage: instances.py <arm> <catalog-dir> <out.json>.

- `secondReadableLagS`: from the catalog being readable on instance A until it is on B.
- `sameCatalog`: both page out the owner and component pairs of the corpus (measure.py's gate).
- `survivorServes`: after `kill -9` of A, B still pages out all of them.
- `survivorChangeS`: from sending B a new component, with A dead, until B serves it. Seikika takes it
  by ingest. Backstage re-reads its catalog file when asked to refresh the location, as its UI does.
- `oneInstanceGetRps`, `twoInstanceGetRps`: entity reads by id at the same total connections. Both
  instances and the load share one machine's CPUs, so this shows interference, not scaling.

The portal here has a remote connector only. A Seikika portal that runs connectors is documented as
one instance (operators/deploy.md, "Plan instances and restarts"); facts.yaml carries that."""
import json
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

import measure
from measure import MCP_TOKEN, digest, expected_owners, get, kill_tree, oha, spread, wait

NEW = "added-after-failover"


class Seikika(measure.Seikika):
    def __init__(self, port):
        self.port = port

    def add(self, catalog):
        self.ingest((json.dumps({"type": "record", "kind": "component",
                                 "externalId": f"catalog:component/{NEW}",
                                 "data": {"name": NEW, "title": NEW, "owner": "g0", "system": "s0",
                                          "lifecycle": "production"}}) + "\n").encode())

    def added(self):
        return get(f"{self.base}/v1/entities/component:{NEW}", self.headers)[0] == 200


class Backstage(measure.Backstage):
    def __init__(self, port):
        self.port = port

    def add(self, catalog):
        entity = {"apiVersion": "backstage.io/v1alpha1", "kind": "Component",
                  "metadata": {"name": NEW, "title": NEW},
                  "spec": {"type": "service", "lifecycle": "production", "owner": "group:g0",
                           "system": "s0"}}
        with (catalog / "catalog.yaml").open("a") as f:
            f.write(f"---\n{json.dumps(entity)}\n")
        agent = {"authorization": f"Bearer {MCP_TOKEN}"}
        _, body = get(f"{self.base}/api/catalog/entities/by-query?filter=kind=location&limit=10", agent)
        for e in json.loads(body)["items"]:
            ref = f"location:{e['metadata'].get('namespace', 'default')}/{e['metadata']['name']}"
            req = urllib.request.Request(
                f"{self.base}/api/catalog/refresh", data=json.dumps({"entityRef": ref}).encode(),
                headers={**agent, "content-type": "application/json"}, method="POST")
            urllib.request.urlopen(req, timeout=30).close()

    def added(self):
        return get(f"{self.base}/api/catalog/entities/by-name/component/default/{NEW}",
                   self.headers)[0] == 200


def owners_of(arm, n):
    return digest(f"{g}/{c}" for g in spread(n)[1] for c in arm.owned(g))


def get_rps(arms, n):
    urls = [arm.reads_url(i) for i in spread(n)[0] for arm in arms]
    return next(iter(oha([("get", urls)], arms[0].headers)))["rps"]


def main():
    kind = {"seikika": Seikika, "backstage": Backstage}[sys.argv[1]]
    # A copy: the change after the failover edits it.
    catalog = Path(tempfile.mkdtemp(prefix="instances-")) / "catalog"
    shutil.copytree(sys.argv[2], catalog)
    out = Path(sys.argv[3])
    n = sum(1 for line in (catalog / "catalog.ndjson").open() if '"component"' in line)
    want = expected_owners(catalog)
    a, b = kind(18101), kind(18102)
    a.log, b.log = (open(out.with_suffix(f".{x}.log"), "w") for x in "ab")
    procs = []
    try:
        # One after the other: neither product claims its first migration can race itself.
        for arm, fresh in ((a, True), (b, False)):
            procs.append(arm.start(catalog, fresh=fresh))
            if not wait(arm.ready, 300, procs[-1]):
                raise SystemExit(f"{arm.name}: instance on {arm.port} is not ready")
        a.load(catalog)
        if not wait(lambda: a.loaded(n), 900):
            raise SystemExit(f"{a.name}: catalog never readable on A")
        seen_a = time.monotonic()
        if not wait(lambda: b.loaded(n), 900):
            raise SystemExit(f"{a.name}: catalog never readable on B")
        lag = time.monotonic() - seen_a
        same = [owners_of(x, n) == want for x in (a, b)]
        one, two = get_rps([a], n), get_rps([a, b], n)
        kill_tree(procs[0].pid)
        procs[0].wait()
        serves = owners_of(b, n) == want
        t0 = time.monotonic()
        b.add(catalog)
        took = wait(b.added, 300) and time.monotonic() - t0
        result = {"arm": a.name, "components": n, "secondReadableLagS": round(lag, 2),
                  "sameCatalog": all(same), "survivorServes": serves,
                  "survivorChangeS": took and round(took, 2),
                  "oneInstanceGetRps": one, "twoInstanceGetRps": two}
    finally:
        for p in procs:
            kill_tree(p.pid)
            p.wait()
        shutil.rmtree(catalog.parent)
    out.write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result))


if __name__ == "__main__":
    main()
