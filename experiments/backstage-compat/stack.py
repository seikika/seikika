#!/usr/bin/env python3
"""Start and stop real Backstage catalog backends for the experiment.

Backstage is installed into BS_WORK (default /tmp/bsc) at pinned versions, as the
backstage-compare harness does, so no Backstage lockfile is committed here."""
import json
import os
import socket
import subprocess
import time
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORK = Path(os.environ.get("BS_WORK", "/tmp/bsc"))
# The Backstage 1.57 line, as resolved by backstage-compare round 3 and npm on 2026-12-06.
PINS = {
    "@backstage/backend-defaults": "0.19.1",
    "@backstage/backend-plugin-api": "1.12.0",
    "@backstage/catalog-client": "1.16.4",
    "@backstage/catalog-model": "1.10.3",
    "@backstage/config": "1.3.11",
    "@backstage/plugin-catalog-backend": "4.0.6",
    "@backstage/plugin-catalog-backend-module-puppetdb": "0.2.28",
    "@backstage/plugin-catalog-node": "3.0.0",
    "better-sqlite3": "12.11.1",
}
COMPANIES = {"acme": 17101, "globex": 17102, "initech": 17103}


def token(company: str) -> str:
    """Each company issues the federator its own read token."""
    return f"{company}-federation-reader-0123456789"


def install(extra: dict | None = None) -> None:
    WORK.mkdir(parents=True, exist_ok=True)
    deps = {**PINS, **(extra or {})}
    pkg = WORK / "package.json"
    want = {"name": "backstage-compat", "private": True, "dependencies": deps}
    if pkg.is_file() and json.loads(pkg.read_text()) == want and (WORK / "node_modules").is_dir():
        return
    pkg.write_text(json.dumps(want, indent=1))
    subprocess.run(["npm", "install", "--no-audit", "--no-fund", "--loglevel=error"], cwd=WORK,
                   check=True)


def config(company: str, port: int, catalog: Path | None, extra: str = "") -> Path:
    locations = f"[{{type: file, target: '{catalog}'}}]" if catalog else "[]"
    text = f"""app: {{baseUrl: 'http://localhost:3000'}}
backend:
  baseUrl: 'http://127.0.0.1:{port}'
  listen: {{port: {port}, host: 127.0.0.1}}
  database: {{client: better-sqlite3, connection: ':memory:'}}
  auth:
    externalAccess:
      - type: static
        options: {{token: '{token(company)}', subject: seikika-federator}}
        accessRestrictions: [{{plugin: catalog}}]
catalog:
  rules: [{{allow: [Component, System, API, Resource, Location, Group, User, Domain]}}]
  processingInterval: {{seconds: 5}}
  locations: {locations}
{extra}"""
    path = WORK / f"app-config.{company}.yaml"
    path.write_text(text)
    return path


def start(company: str, port: int, catalog: Path | None = None, modules: list[str] = (),
          extra: str = "", env: dict | None = None) -> subprocess.Popen:
    with socket.socket() as probe:  # a server left from an earlier run would answer for this one
        if probe.connect_ex(("127.0.0.1", port)) == 0:
            raise SystemExit(f"{company}: port {port} is already in use; stop the earlier run first")
    cfg = config(company, port, catalog, extra)
    log = open(WORK / f"{company}.log", "w")
    proc = subprocess.Popen(
        ["node", str(HERE / "backstage" / "server.cjs"), "--config", str(cfg)],
        cwd=WORK, stdout=log, stderr=subprocess.STDOUT,
        env={**os.environ, "NODE_PATH": str(WORK / "node_modules"),
             "BS_MODULES": ",".join(modules), **(env or {})})
    url = f"http://127.0.0.1:{port}/.backstage/health/v1/readiness"
    for _ in range(120):
        try:
            if urllib.request.urlopen(url, timeout=2).status == 200:
                return proc
        except OSError:
            time.sleep(0.5)
    proc.kill()
    raise SystemExit(f"{company}: Backstage did not become ready; see {WORK / (company + '.log')}")


def entities(company: str, port: int, kind: str | None = None) -> list:
    """Every entity, through the same REST API the federator reads."""
    q = f"&filter=kind={kind}" if kind else ""
    req = urllib.request.Request(
        f"http://127.0.0.1:{port}/api/catalog/entities/by-query?limit=500{q}",
        headers={"Authorization": f"Bearer {token(company)}"})
    return json.load(urllib.request.urlopen(req, timeout=10))["items"]


def wait_for(company: str, port: int, count: int, timeout: float = 60) -> None:
    """A file location is processed asynchronously; wait until the catalog has `count` entities
    besides its Location entities."""
    end = time.time() + timeout
    while time.time() < end:
        have = [e for e in entities(company, port) if e["kind"] != "Location"]
        if len(have) >= count:
            return
        time.sleep(0.5)
    raise SystemExit(f"{company}: {len(have)} of {count} entities after {timeout}s")
