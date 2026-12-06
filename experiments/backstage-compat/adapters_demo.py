#!/usr/bin/env python3
"""Connector adapters in both directions (docs/design/backstage-compatibility.md §6).

Usage: adapters_demo.py <out.json>

1. Backstage → Seikika. Backstage's PuppetDB entity provider, unmodified from npm, runs as a
   Seikika connector through adapters/backstage-provider-host, against a stand-in PuppetDB.
   The conformance kit runs on it, and Seikika scores the hosts it reports.
2. Seikika → Backstage. A Backstage backend with adapters/backstage-module-seikika runs two Seikika
   connectors as entity providers: the Rust git-files binary over a tree of repositories, and the
   publication connector over the report Seikika wrote in step 1. So data from a Backstage plugin,
   scored by Seikika, lands back in a Backstage catalog with its levels as annotations.
3. A scan that fails removes nothing: the publication disappears, the provider runs again, and
   Backstage keeps every entity.
Exits 1 if a claim fails."""
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import stack

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SEIKIKA = ROOT / "target" / "debug" / "seikika"
PUPPETDB = 17120
HUB = 17110


def check(results, name, ok, detail):
    results.append({"claim": name, "pass": bool(ok), "detail": detail})
    print(("PASS " if ok else "FAIL ") + name + f"  ({detail})")


def main():
    stack.install()
    env = {**os.environ, "NODE_PATH": str(stack.WORK / "node_modules"),
           "PUPPETDB_URL": f"http://127.0.0.1:{PUPPETDB}"}
    results, measured = [], {}
    tmp = Path(tempfile.mkdtemp(prefix="bsc-adapters-"))
    puppet = subprocess.Popen([sys.executable, str(HERE / "fixtures" / "fake_puppetdb.py"), str(PUPPETDB)])
    hub = None
    try:
        time.sleep(0.5)
        portal = "adapters/backstage-provider-host/portal"
        conf = subprocess.run([str(SEIKIKA), "connector", "test", "--name", "puppetdb", "--portal", portal,
                               "--", "node", "adapters/backstage-provider-host/host.cjs"],
                              cwd=HERE, env=env, capture_output=True, text=True)
        last = conf.stdout.strip().splitlines()[-1]
        check(results, "an unmodified Backstage entity provider passes the Seikika connector conformance kit",
              conf.returncode == 0 and "0 failed" in last, last)
        t = time.monotonic()
        rep = json.loads(subprocess.run([str(SEIKIKA), "report", portal, "-o", "json"], cwd=HERE, env=env,
                                        capture_output=True, text=True, check=True).stdout)
        measured["providerReportS"] = round(time.monotonic() - t, 2)
        levels = {e: s["level"] for e, s in rep["scores"]["config-management"].items()}
        measured["hostLevels"] = levels
        check(results, "Seikika scores what the Backstage provider reported",
              levels.get("host:db-01.acme.example") == "none" and len(levels) == 3,
              f"{levels}")

        # The report Seikika publishes, for step 2.
        subprocess.run([str(SEIKIKA), "report", portal, "-o", "web", "--out", str(tmp / "web")],
                       cwd=HERE, env=env, capture_output=True, check=True)
        pub = tmp / "report.json"
        pub.write_bytes((tmp / "web" / "report.json").read_bytes())

        repos = tmp / "repos"
        for repo, docs in {"checkout": ["Component checkout service shop", "API cart openapi shop"],
                           "search": ["Component search service find"]}.items():
            (repos / repo).mkdir(parents=True)
            text = "\n---\n".join(
                f"apiVersion: backstage.io/v1alpha1\nkind: {k}\nmetadata: {{name: {n}}}\n"
                f"spec: {{type: {t}, lifecycle: production, owner: group:{o}"
                + (", definition: x}" if k == "API" else "}") for k, n, t, o in (d.split() for d in docs))
            (repos / repo / "catalog-info.yaml").write_text(text + "\n")
        extra = f"""  providers:
    seikika:
      repos:
        command: ['{ROOT / "target" / "debug" / "seikika-connector-git-files"}']
        config: {{org: acme, root: '{repos}', splitKinds: true}}
        kinds: [component, api]
        mapping: catalog-info
        frequency: 2
      scores:
        command: [node, '{HERE / "connectors" / "seikika-publication.mjs"}']
        config: {{path: '{pub}'}}
        kinds: [entity]
        mapping: seikika-publication
        entityKinds: [Host]
        frequency: 2
"""
        hub = stack.start("hub", HUB, None, modules=[str(HERE / "adapters" / "backstage-module-seikika" / "index.cjs")],
                          extra=extra)
        end = time.time() + 30
        while time.time() < end:
            ents = stack.entities("hub", HUB)
            if len(ents) >= 6:
                break
            time.sleep(0.5)
        names = sorted(f"{e['kind']}:{e['metadata']['name']}" for e in ents)
        measured["backstageEntities"] = names
        check(results, "a Seikika connector binary feeds a Backstage catalog",
              {"API:cart", "Component:checkout", "Component:search"} <= set(names),
              "git-files → Component:checkout, Component:search, API:cart")
        db = next((e for e in ents if e["metadata"]["name"] == "db-01.acme.example"), None)
        ann = db["metadata"]["annotations"] if db else {}
        check(results, "a Backstage plugin's data, scored by Seikika, returns to Backstage with its level",
              ann.get("seikika.com/level-config-management") == "none"
              and ann.get("seikika.com/entity") == "host:db-01.acme.example",
              f"db-01 annotations {json.dumps({k: v for k, v in ann.items() if k.split('/', 1)[0] == 'seikika.com'})}")

        before = len(ents)
        log_at = (stack.WORK / "hub.log").stat().st_size
        pub.unlink()
        time.sleep(6)  # three provider runs
        after = len(stack.entities("hub", HUB))
        with open(stack.WORK / "hub.log", "rb") as f:
            f.seek(log_at)
            log = f.read().decode("utf-8", "replace")  # only what was logged after the publication vanished
        check(results, "a failed scan removes nothing from Backstage",
              after == before and "seikika-connector:scores: 0 entities, delta (incomplete scan" in log,
              f"{before} entities before the publication vanished, {after} after")
    finally:
        puppet.kill()
        if hub:
            hub.kill()
    Path(sys.argv[1]).write_text(json.dumps({"claims": results, "measured": measured}, indent=2) + "\n")
    sys.exit(0 if all(r["pass"] for r in results) else 1)


if __name__ == "__main__":
    main()
