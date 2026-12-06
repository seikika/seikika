#!/usr/bin/env python3
"""One Seikika portal over three real Backstage deployments (docs/design/backstage-compatibility.md
§4). Usage: federation_demo.py <out.json>

Starts Acme, Globex and Initech as Backstage catalog backends, each with its own catalog and token;
serves portal/ against them, with one connector entry per deployment; then checks each claim and
writes what it measured. Exits 1 if a claim fails. Needs Node, npm and `cargo build`."""
import json
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

import stack

HERE = Path(__file__).resolve().parent
SEIKIKA = HERE.parents[1] / "target" / "debug" / "seikika"
URL = "http://127.0.0.1:18210"
STATE = Path(os.environ.get("SEIKIKA_STATE_DIR", "/tmp/bsc-state"))
COUNTS = {"acme": 10, "globex": 8, "initech": 4}  # entities besides Location, per catalog


def env() -> dict:
    out = {**os.environ, "SEIKIKA_STATE_DIR": str(STATE), "SEIKIKA_URL": URL,
           "SEIKIKA_AS": "ada@acme.example"}
    for company, port in stack.COMPANIES.items():
        out[f"{company.upper()}_BACKSTAGE_URL"] = f"http://127.0.0.1:{port}"
        out[f"{company.upper()}_BACKSTAGE_TOKEN"] = stack.token(company)
    return out


def seikika(*args) -> dict | str:
    out = subprocess.run([str(SEIKIKA), *args], cwd=HERE, env=env(), capture_output=True,
                         text=True, check=True).stdout
    return json.loads(out) if "-o" in args else out


def component_ids() -> list:
    """Component ids from `seikika query -o json`, whatever key holds the list."""
    out = seikika("query", "--kind", "Component", "-o", "json")
    rows = out if isinstance(out, list) else next(v for v in out.values() if isinstance(v, list))
    return sorted(e["id"] for e in rows)


def check(results: list, name: str, ok: bool, detail) -> None:
    results.append({"claim": name, "pass": bool(ok), "detail": detail})
    print(("PASS " if ok else "FAIL ") + name + f"  ({detail})")


def main() -> None:
    stack.install()
    procs = {}
    results, measured = [], {}
    try:  # every server started is stopped, even when a later one fails to start
        for company, port in stack.COMPANIES.items():
            procs[company] = stack.start(company, port, HERE / "backstage" / "catalogs" / f"{company}.yaml")
        for company, port in stack.COMPANIES.items():
            stack.wait_for(company, port, COUNTS[company])
        records = sum(len([e for e in stack.entities(c, p) if e["kind"] == "Component"])
                      for c, p in stack.COMPANIES.items())
        t = time.monotonic()
        report = seikika("report", "portal", "-o", "json")
        measured["reportS"] = round(time.monotonic() - t, 2)
        measured["levels"] = {e: s["level"] for e, s in report["scores"]["group-catalog"].items()}
        subprocess.run([str(SEIKIKA), "serve", "portal", "--listen", URL.removeprefix("http://"),
                        "--detach"], cwd=HERE, env=env(), check=True, capture_output=True)
        time.sleep(3)
        ids = component_ids()
        measured["components"] = ids
        check(results, "seven Backstage components become six Seikika components", len(ids) == 6,
              f"{records} records → {len(ids)} entities")
        check(results, "the same repository in two deployments is one component",
              "component:acme/design-system" in ids and not any("shared-ui" in i for i in ids),
              "acme design-system + globex shared-ui → component:acme/design-system")
        check(results, "one name in two deployments for two repositories stays two components",
              {"component:acme/payments", "component:globex/payments"} <= set(ids),
              "component:default/payments in acme and globex")
        ds = seikika("get", "component:acme/design-system", "-o", "json")
        check(results, "the acquirer's claim wins a conflict, by declared precedence",
              ds["fields"]["owner"] == "group:acme/platform"
              and ds["provenance"]["owner"] == "connector:acme",
              f"owner {ds['fields']['owner']} from {ds['provenance']['owner']} (globex claimed group:globex/web)")
        jun = seikika("get", "user:jun@acme.example", "-o", "json")
        gp = seikika("get", "group:globex/payments", "-o", "json")
        check(results, "a person in two deployments is one user, a member of teams in both",
              jun["kind"] == "User" and "jun@acme.example" in gp["fields"]["members"],
              "acme jun + globex jpark → user:jun@acme.example; member of group:globex/payments")
        api = seikika("get", "api:acme/identity", "-o", "json")
        check(results, "an approved alias joins one company's API to another's consumers",
              api["fields"]["consumers"] == ["component:initech/tps-reports"],
              f"api:acme/identity consumers {api['fields']['consumers']}")

        # Scoped refresh: change Initech's catalog, let Backstage reprocess, refresh one entity.
        catalog = HERE / "backstage" / "catalogs" / "initech.yaml"
        original = catalog.read_text()
        try:
            catalog.write_text(original.replace("lifecycle: deprecated", "lifecycle: production"))
            end = time.time() + 30
            while time.time() < end:
                comp = [e for e in stack.entities("initech", 17103, "component")]
                if comp and comp[0]["spec"]["lifecycle"] == "production":
                    break
                time.sleep(0.5)
            t = time.monotonic()
            seikika("refresh", "component:initech/tps-reports", "-o", "json")
            measured["refreshS"] = round(time.monotonic() - t, 2)
            after = seikika("get", "component:initech/tps-reports", "-o", "json")
            check(results, "a refresh by id reads one entity from Backstage and waits for it",
                  after["fields"]["lifecycle"] == "production",
                  f"lifecycle deprecated → {after['fields']['lifecycle']} in {measured['refreshS']} s")
        finally:
            catalog.write_text(original)

        # An outage: Globex's Backstage stops, and its connector registers again and resyncs.
        procs["globex"].send_signal(signal.SIGTERM)
        procs["globex"].wait()
        for line in subprocess.run(["pgrep", "-f", "connectors/backstage-catalog.mjs"],
                                   capture_output=True, text=True).stdout.split():
            environ = Path(f"/proc/{line}/environ")
            if environ.is_file() and b'"deployment":"globex"' in environ.read_bytes():
                os.kill(int(line), signal.SIGTERM)
        time.sleep(5)
        # The portal must have tried Globex and failed, or the claim below tests nothing.
        tried = subprocess.run([str(SEIKIKA), "refresh", "component:globex/ledger", "-o", "json"],
                               cwd=HERE, env=env(), capture_output=True, text=True)
        try:
            commands = json.loads(tried.stdout).get("commands", [])
        except ValueError:
            commands = []
        globex = [c for c in commands if c.get("connector") == "globex"]
        measured["outageRefresh"] = [{k: c.get(k) for k in ("connector", "status", "errors")} for c in globex] \
            or (tried.stdout + tried.stderr).strip()[:300]
        failed = bool(globex) and all(c.get("status") != "succeeded" for c in globex)
        kept = component_ids()
        check(results, "a deployment that goes down keeps its last entities; the others are untouched",
              failed and kept == ids,
              f"refresh from Globex {'failed' if failed else 'succeeded'}; "
              f"{len(kept)} components after Globex stopped")
    finally:
        subprocess.run([str(SEIKIKA), "serve", "portal", "--stop"], cwd=HERE, env=env(),
                       capture_output=True)
        for p in procs.values():
            p.kill()
    Path(sys.argv[1]).write_text(json.dumps({"claims": results, "measured": measured}, indent=2) + "\n")
    sys.exit(0 if all(r["pass"] for r in results) else 1)


if __name__ == "__main__":
    main()
