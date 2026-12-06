#!/usr/bin/env python3
"""Backstage's Catalog REST API answered from Seikika (docs/design/backstage-compatibility.md §7).

Usage: compat_demo.py <out.json>

Starts the three Backstage deployments of federation_demo.py, serves portal/ over them, starts
compat-api/server.mjs in front of the portal, and reads it with Backstage's own catalog client
and validators (compat-api/check.cjs). Exits 1 if a claim fails."""
import json
import os
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

import stack
from federation_demo import COUNTS, SEIKIKA, URL, env

HERE = Path(__file__).resolve().parent
SHIM = 17130


def main():
    stack.install()
    procs, shim = [], None
    try:  # every server started is stopped, even when a later one fails to start
        for c, p in stack.COMPANIES.items():
            procs.append(stack.start(c, p, HERE / "backstage" / "catalogs" / f"{c}.yaml"))
        for c, p in stack.COMPANIES.items():
            stack.wait_for(c, p, COUNTS[c])
        subprocess.run([str(SEIKIKA), "serve", "portal", "--listen", URL.removeprefix("http://"), "--detach"],
                       cwd=HERE, env=env(), check=True, capture_output=True)
        time.sleep(3)
        shim = subprocess.Popen(["node", str(HERE / "compat-api" / "server.mjs")],
                                env={**env(), "PORT": str(SHIM)})
        for _ in range(40):
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{SHIM}/api/catalog/healthz", timeout=1)
                break
            except OSError:
                time.sleep(0.25)
        out = Path(sys.argv[1])
        out.unlink(missing_ok=True)  # a crashed check must not leave the last run's passes behind
        control = [f"http://127.0.0.1:{stack.COMPANIES['acme']}", stack.token("acme")]
        run = subprocess.run(["node", str(HERE / "compat-api" / "check.cjs"), f"http://127.0.0.1:{SHIM}", str(out),
                              *control],
                             env={**os.environ, "NODE_PATH": str(stack.WORK / "node_modules")})
        claims = json.loads(out.read_text())["claims"] if out.is_file() else []
        out.write_text(json.dumps({"client": "@backstage/catalog-client " + stack.PINS["@backstage/catalog-client"],
                                   "model": "@backstage/catalog-model " + stack.PINS["@backstage/catalog-model"],
                                   "claims": claims}, indent=2) + "\n")
        sys.exit(run.returncode)
    finally:
        if shim:
            shim.kill()
        subprocess.run([str(SEIKIKA), "serve", "portal", "--stop"], cwd=HERE, env=env(), capture_output=True)
        for p in procs:
            p.kill()


if __name__ == "__main__":
    main()
