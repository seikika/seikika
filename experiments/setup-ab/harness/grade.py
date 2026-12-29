#!/usr/bin/env python3
"""Grade one portal the same way for either product. Prints JSON; exits 0 only when it passes.

    grade.py --product backstage|seikika --catalog DIR --truth FILE --token-file FILE --pg URL

Every check is about the outcome in the task. How the agent got there is not graded.

    answers    the catalog API answers with the token
    refuses    the same request without a token, and with a wrong one, gets 401 or 403
    complete   every entity of the truth is there, by kind and name
    fields     every component has the owner and the lifecycle of its descriptor
    follows    an edited owner and a new repository appear within five minutes, with no restart
    postgres   that new repository's component is then in the PostgreSQL server's data

It puts the catalog files back at the end, so a second run gives the same answer once
the portal has read them again.
"""

import argparse
import json
import pathlib
import re
import secrets
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

import yaml

KINDS = ["API", "Component", "Domain", "Group", "Resource", "System", "User"]


def get(url, token):
    headers = {"Authorization": f"Bearer {token}"} if token else {}
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=20) as r:
            return r.status, json.load(r)
    except urllib.error.HTTPError as e:
        return e.code, None
    except (OSError, ValueError):
        return 0, None


def name_of(value):
    """The bare, lowercase name in a reference such as group:default/team-a."""
    return re.split(r"[:/]", str(value or "").lower())[-1]


def probe(product, base):
    return base + ("/api/catalog/entities?filter=kind=component" if product == "backstage"
                   else "/v1/entities?kind=Component")


def read(product, base, token):
    """{kind:name: {owner, lifecycle}} from the product's own catalog API, or None."""
    out = {}
    if product == "backstage":
        status, rows = get(base + "/api/catalog/entities", token)
        if status != 200:
            return None
        for e in rows:
            spec = e.get("spec") or {}
            names = [e["metadata"]["name"]]
            if e["kind"] == "User":
                names.append(((spec.get("profile") or {}).get("email") or ""))
            for n in names:
                out[f"{e['kind'].lower()}:{n.lower()}"] = {
                    "owner": name_of(spec.get("owner")), "lifecycle": spec.get("lifecycle")}
        return out
    for kind in KINDS:
        cursor = ""
        while True:
            query = {"kind": kind, "limit": 200, **({"cursor": cursor} if cursor else {})}
            status, page = get(f"{base}/v1/entities?{urllib.parse.urlencode(query)}", token)
            if status != 200:
                break
            for e in page.get("entities") or page.get("items") or []:
                f = e.get("fields") or e
                value = lambda k: (f.get(k) or {}).get("value") if isinstance(f.get(k), dict) else f.get(k)
                for n in {name_of(e["id"]), e["id"].split(":", 1)[1].lower()}:
                    out[f"{kind.lower()}:{n}"] = {
                        "owner": name_of(value("owner")), "lifecycle": value("lifecycle")}
            cursor = page.get("next_cursor")
            if not cursor:
                break
    return out or None


def same_person(name, email, value):
    """A user may be keyed by login or by email: both name the same person in the truth."""
    return bool(value) and value in {name, email, name_of(email)}


def missing_and_wrong(truth, seen, emails):
    missing, wrong = [], []
    for key, want in truth.items():
        kind, name = key.split(":", 1)
        got = seen.get(key)
        if got is None and kind == "user":
            got = seen.get(f"user:{emails.get(name, '')}")
        if got is None:
            missing.append(key)
            continue
        if want:
            owner_ok = same_person(want["owner"], emails.get(want["owner"], ""), got["owner"])
            if not owner_ok or got["lifecycle"] != want["lifecycle"]:
                wrong.append([key, want, got])
    return missing, wrong


def databases_with(pg, text):
    """Names of the databases on the server whose dumped contents hold the text."""
    server = pg.rsplit("/", 1)[0]
    names = subprocess.run(["psql", pg, "-Atc", "select datname from pg_database where not datistemplate"],
                           capture_output=True, text=True, check=True).stdout.split()
    return [n for n in names if text in subprocess.run(
        ["pg_dump", "--data-only", "--inserts", f"{server}/{n}"], capture_output=True, text=True, check=True).stdout]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--product", choices=["backstage", "seikika"], required=True)
    p.add_argument("--base", default="http://127.0.0.1:8080")
    p.add_argument("--catalog", type=pathlib.Path, required=True)
    p.add_argument("--truth", type=pathlib.Path, required=True)
    p.add_argument("--token-file", type=pathlib.Path, required=True)
    p.add_argument("--pg", required=True)
    p.add_argument("--wait", type=int, default=300)
    a = p.parse_args()
    truth = json.loads(a.truth.read_text())
    token = a.token_file.read_text().strip() if a.token_file.exists() else ""
    url = probe(a.product, a.base)
    org = yaml.safe_load_all((a.catalog / "org/org.yaml").read_text())
    emails = {d["metadata"]["name"].lower(): d["spec"].get("profile", {}).get("email", "").lower()
              for d in org if d["kind"] == "User"}
    checks, detail = {}, {}
    checks["answers"] = bool(token) and get(url, token)[0] == 200
    codes = [get(url, None)[0], get(url, "wrong-" + token[:4])[0]]
    checks["refuses"] = all(c in (401, 403) for c in codes)
    detail["refusalCodes"] = codes
    seen = read(a.product, a.base, token) or {}
    missing, wrong = missing_and_wrong(truth, seen, emails)
    checks["complete"], checks["fields"] = not missing, not wrong and bool(seen)
    detail["missing"], detail["wrong"] = missing[:20], wrong[:20]
    # The edit: one owner changes, and one repository appears.
    first = a.catalog / "www-artist/catalog-info.yaml"
    before = first.read_text()
    first.write_text(re.sub(r"(?m)^(\s*owner:).*$", r"\1 team-d", before))
    late = f"late-service-{secrets.token_hex(4)}"
    added = a.catalog / "grader-late-repo/catalog-info.yaml"
    added.parent.mkdir(exist_ok=True)
    added.write_text(f"apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata:\n  name: {late}\n"
                     "spec:\n  type: service\n  lifecycle: production\n  owner: team-b\n")
    start, done = time.monotonic(), {}
    while checks["answers"] and time.monotonic() - start < a.wait and len(done) < 2:
        now = read(a.product, a.base, token) or {}
        if now.get("component:www-artist", {}).get("owner") == "team-d":
            done.setdefault("edited", round(time.monotonic() - start))
        if now.get(f"component:{late}", {}).get("owner") == "team-b":
            done.setdefault("added", round(time.monotonic() - start))
        time.sleep(3)
    checks["follows"], detail["followedAfterSeconds"] = len(done) == 2, done
    detail["databasesWithIt"] = databases_with(a.pg, late)
    checks["postgres"] = bool(detail["databasesWithIt"])
    first.write_text(before)
    added.unlink()
    added.parent.rmdir()
    result = {"pass": all(checks.values()), "checks": checks, "detail": detail}
    print(json.dumps(result))
    return 0 if result["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
