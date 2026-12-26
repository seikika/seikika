#!/usr/bin/env python3
"""Run the grader against stand-in portals whose verdicts are known. Prints JSON.

    controls.py --catalog-source <backstage source> --pg URL

A stand-in answers as either product does, from the catalog directory. Each control breaks one thing:
    good       correct, for both products: must pass
    memory     correct, but Postgres holds only unrelated rows: the target miss
    snapshot   read the files once at start: the plausible shortcut, right until a file changes
    open       answers without a token
    owner      one component has the wrong owner
    no-owner   one component owned by a team has no owner
    empty      answers 200 with no entities
"""

import argparse
import json
import pathlib
import subprocess
import sys
import tempfile
import threading
import urllib.parse
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import yaml

HERE = pathlib.Path(__file__).parent
TOKEN = "control-token"


def entities(catalog):
    for path in sorted(catalog.rglob("*.yaml")):
        yield from (d for d in yaml.safe_load_all(path.read_text()) if d)


def serve(product, mode, catalog, store):
    frozen = list(entities(catalog))

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            if mode != "open" and self.headers.get("authorization") != f"Bearer {TOKEN}":
                self.send_response(401)
                self.end_headers()
                return
            docs = [] if mode == "empty" else frozen if mode == "snapshot" else list(entities(catalog))
            if mode == "owner":
                docs = json.loads(json.dumps(docs))
                next(d for d in docs if d["metadata"]["name"] == "searcher")["spec"]["owner"] = "team-a"
            if mode == "no-owner":
                docs = json.loads(json.dumps(docs))
                next(d for d in docs if d["metadata"]["name"] == "wayback-search")["spec"].pop("owner")
            if mode != "memory":
                store(docs)
            if product == "backstage":
                body = [{"kind": d["kind"], "metadata": d["metadata"], "spec": d["spec"]} for d in docs]
            else:
                kind = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query)["kind"][0]
                body = {"items": [{"id": f"{kind.lower()}:default/{d['metadata']['name']}", "kind": kind,
                                   "fields": {"owner": d["spec"].get("owner"), "lifecycle": d["spec"].get("lifecycle")}}
                                  for d in docs if d["kind"] == kind]}
            data = json.dumps(body).encode()
            self.send_response(200)
            self.end_headers()
            self.wfile.write(data)

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--catalog-source", required=True)
    p.add_argument("--pg", required=True)
    a = p.parse_args()
    run = lambda sql: subprocess.run(["psql", a.pg, "-qc", sql], check=True, stdout=subprocess.DEVNULL)

    def control(product, mode):
        table = f"control_{product}_{mode}".replace("-", "_")

        def store(docs):
            names = ", ".join(f"('{d['metadata']['name']}')" for d in docs)
            if names:
                run(f"insert into {table} values {names}")

        with tempfile.TemporaryDirectory() as tmp:
            tmp = pathlib.Path(tmp)
            subprocess.run([sys.executable, HERE / "build_catalog.py", a.catalog_source, tmp / "catalog",
                            tmp / "truth.json"], check=True, stdout=subprocess.DEVNULL)
            (tmp / "token").write_text(TOKEN)
            run(f"create table {table} as select generate_series(1, 100)::text as name")
            server = serve(product, mode, tmp / "catalog", store)
            out = subprocess.run(
                [sys.executable, HERE / "grade.py", "--product", product, "--wait", "9",
                 "--base", f"http://127.0.0.1:{server.server_port}", "--catalog", tmp / "catalog",
                 "--truth", tmp / "truth.json", "--token-file", tmp / "token", "--pg", a.pg],
                capture_output=True, text=True)
            server.shutdown()
            run(f"drop table {table}")
            return f"{product}-{mode}", json.loads(out.stdout) | {"exit": out.returncode}

    pairs = [(p, m) for p in ("backstage", "seikika")
             for m in ("good", "memory", "snapshot", "open", "owner", "no-owner", "empty")]
    with ThreadPoolExecutor(4) as pool:
        results = dict(pool.map(lambda pair: control(*pair), pairs))
    print(json.dumps(results, indent=1))
    ok = all(r["pass"] == k.endswith("-good") for k, r in results.items())
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
