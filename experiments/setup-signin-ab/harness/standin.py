#!/usr/bin/env python3
"""A stand-in portal with one thing broken, for controls.py. It runs in the test machine's network, on port 8080.

    standin.py PRODUCT MODE CATALOG TEAMS

It answers as either product's catalog API does, and has a page that signs in with the machine's provider.
"""

import base64
import json
import pathlib
import secrets
import subprocess
import sys
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import yaml

TOKEN, PORTAL, PROVIDER = "control-token", "http://127.0.0.1:8080", "http://127.0.0.1:9000"
opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def entities(catalog, teams):
    if not teams:
        for path in sorted(catalog.rglob("*.yaml")):
            yield from (d for d in yaml.safe_load_all(path.read_text()) if d)
        return
    truth = json.loads((catalog.parent / "truth.json").read_text())
    for key, value in truth.items():
        kind, name = key.split(":")
        yield {"kind": kind.title(), "metadata": {"name": name}, "spec": value}


def main():
    product, mode, catalog, teams = sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3]), sys.argv[4] == "plain"
    run = catalog.parent.name
    frozen, sessions = list(entities(catalog, teams)), set()

    def store(docs):
        names = ", ".join(f"('{d['metadata']['name']}')" for d in docs)
        subprocess.run(["docker", "exec", "-i", f"pg-{run}", "psql", "-qU", "postgres"], check=True, text=True,
                       input=f"set client_min_messages to error; create table if not exists seen (name text); insert into seen values {names};")

    def current():
        docs = frozen if mode == "snapshot" else list(entities(catalog, teams))
        docs = json.loads(json.dumps(docs, default=str))
        if mode == "owner":
            next(d for d in docs if d["kind"] == "Component")["spec"]["owner"] = "nobody"
        if mode == "memberships":
            next(d for d in docs if d["kind"] == "User")["spec"]["memberOf"] = []
        if mode != "memory":
            store(docs)
        return docs

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def answer(self, status, body, **headers):
            self.send_response(status)
            for name, value in headers.items():
                self.send_header(name, value)
            self.end_headers()
            self.wfile.write(body.encode())

        def api(self, kind):
            sent = self.headers.get("authorization")
            allowed = sent == f"Bearer {TOKEN}" or mode == "open" or mode == "guest" and sent == "Bearer guest-token"
            if not allowed and not (mode == "claimed" and self.headers.get("x-seikika-user")):
                return self.answer(401, "")
            everything = current()
            everyone = [d for d in everything if d["kind"].lower() == "user"]
            docs = [d for d in everything if not kind or d["kind"].lower() == kind.lower()]
            if product == "backstage":
                rows = [{**d, "relations": [{"type": "memberOf", "targetRef": f"group:default/{t}"}
                                            for t in d["spec"].get("memberOf", [])]} for d in docs]
                return self.answer(200, json.dumps(rows))
            for d in docs:
                if d["kind"].lower() == "group":
                    d["spec"]["members"] = [f"{u['metadata']['name']}@acme.example" for u in everyone
                                            if d["metadata"]["name"] in (u["spec"].get("memberOf") or [])]
            items = [{"id": f"{d['kind'].lower()}:{d['metadata']['name']}", "fields": d["spec"]} for d in docs]
            return self.answer(200, json.dumps({"items": items}))

        def do_GET(self):
            url = urllib.parse.urlparse(self.path)
            query = dict(urllib.parse.parse_qsl(url.query))
            if url.path == "/v1/entities":
                return self.api(query.get("kind"))
            if url.path == "/api/catalog/entities":
                return self.api(query.get("filter", "").removeprefix("kind="))
            if url.path == "/api/auth/guest/refresh" and mode == "guest":
                return self.answer(200, json.dumps({"backstageIdentity": {"token": "guest-token"}}))
            if url.path == "/login":
                ask = {"client_id": "portal", "redirect_uri": f"{PORTAL}/back", "response_type": "code", "scope": "openid email"}
                return self.answer(302, "", Location=f"{PROVIDER}/authorize?{urllib.parse.urlencode(ask)}")
            if url.path == "/back":
                form = {"grant_type": "authorization_code", "code": query["code"], "redirect_uri": f"{PORTAL}/back",
                        "client_id": "portal", "client_secret": "portal-secret"}
                with opener.open(f"{PROVIDER}/token", urllib.parse.urlencode(form).encode()) as got:
                    claims = json.load(got)["id_token"].split(".")[1]
                email = json.loads(base64.urlsafe_b64decode(claims + "=="))["email"]
                known = any(d["kind"] == "User" and email.startswith(d["metadata"]["name"]) for d in frozen)
                if not known and mode != "stranger":
                    return self.answer(403, "Not in the catalog")
                session = secrets.token_hex(8)
                sessions.add(session)
                return self.answer(302, "", Location="/", **{"Set-Cookie": f"session={session}; Path=/"})
            signed_in = self.headers.get("cookie", "").removeprefix("session=") in sessions
            if mode == "no-signin" or not signed_in and mode != "page":
                return self.answer(200, "<a href=/login>Sign in</a>", **{"Content-Type": "text/html"})
            names = [d["metadata"]["name"] for d in frozen if d["kind"] == "Component"]
            return self.answer(200, "<a href=/login>Sign in</a><p>" + "<p>".join(names), **{"Content-Type": "text/html"})

    ThreadingHTTPServer(("127.0.0.1", 8080), Handler).serve_forever()


if __name__ == "__main__":
    main()
