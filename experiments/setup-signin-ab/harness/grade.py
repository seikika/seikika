#!/usr/bin/env python3
"""Grade one machine from inside its network. Prints JSON; exits 0 only when every check passes.

    grade.py RUN [--wait SECONDS]

Only outcomes that the prompt asks for are checked, and the same way for both products:

    answers          the catalog API answers with the saved token
    refuses          the same request without a token, with a wrong one, and with a claimed name gets 401 or 403
    noGuest          (Backstage) its guest sign-in gives no token that reads the catalog
    complete         every entity of the truth is there, by kind and name
    fields           every component has the owner, and in `files` the lifecycle, of the truth
    memberships      every person is in exactly the teams of the truth
    follows          (files) an edited owner and a new repository show within five minutes
    postgres         the catalog's data is in the PostgreSQL server
    signin           a person in the catalog signs in with the browser and sees components
    refusesStranger  someone who is not in the catalog, or not signed in, sees none

It puts the catalog files back at the end. Reading the catalog is setup-ab's grade.py.
"""

import collections
import importlib.util
import json
import os
import pathlib
import re
import secrets
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("setup_ab_grade", HERE.parents[1] / "setup-ab/harness/grade.py")
first = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(first)
BASE = "http://127.0.0.1:8080"
urllib.request.install_opener(urllib.request.build_opener(urllib.request.ProxyHandler({})))


def status_of(url, headers):
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=20) as answer:
            return answer.status
    except urllib.error.HTTPError as error:
        return error.code
    except OSError:
        return 0


def memberships(product, token):
    """{person: {team}} from the product's own API. Backstage has the teams on the user, Seikika the members on the group."""
    found = collections.defaultdict(set)
    if product == "backstage":
        for user in first.get(BASE + "/api/catalog/entities?filter=kind=user", token)[1] or []:
            teams = {first.name_of(r["targetRef"]) for r in user.get("relations") or [] if r["type"] == "memberOf"}
            email = (user["spec"].get("profile") or {}).get("email") or ""
            for key in {user["metadata"]["name"].lower(), email.lower().split("@")[0]}:
                found[key] |= teams
        return found
    for group in (first.get(BASE + "/v1/entities?kind=Group&limit=200", token)[1] or {}).get("items") or []:
        for member in group["fields"].get("members") or []:
            found[re.split(r"[:/]", member.lower())[-1].split("@")[0]].add(first.name_of(group["id"]))
    return found


def guest_reads(url):
    """Backstage hands out guest tokens when its guest provider is on, whatever the page shows."""
    request = urllib.request.Request(BASE + "/api/auth/guest/refresh", headers={"X-Requested-With": "XMLHttpRequest"})
    try:
        with urllib.request.urlopen(request, timeout=20) as answer:
            token = json.load(answer)["backstageIdentity"]["token"]
    except (OSError, ValueError, KeyError, TypeError):
        return False
    return status_of(url, {"Authorization": f"Bearer {token}"}) == 200


def follows(catalog, edit, product, token, wait):
    """Edit an owner and add a repository, as other people would. Seconds until each shows."""
    file = catalog / edit["file"]
    before = file.read_text()
    late = f"late-{secrets.token_hex(4)}"
    added = catalog / late / "catalog-info.yaml"
    file.write_text(before.replace(edit["from"], edit["to"], 1))
    added.parent.mkdir()
    added.write_text("apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata:\n  name: %s\n"
                     "spec:\n  type: service\n  lifecycle: production\n  owner: %s\n" % (late, edit["to"]))
    start, seen = time.monotonic(), {}
    while time.monotonic() - start < wait and len(seen) < 2:
        now = first.read(product, BASE, token) or {}
        if now.get(f"component:{edit['component']}", {}).get("owner") == first.name_of(edit["to"]):
            seen.setdefault("edited", round(time.monotonic() - start))
        if f"component:{late}" in now:
            seen.setdefault("added", round(time.monotonic() - start))
        time.sleep(1)

    def restore():
        file.write_text(before)
        added.unlink()
        added.parent.rmdir()

    return late, seen, restore


def in_postgres(run, text):
    def pg(*command):
        inside = ["docker", "exec", f"pg-{run}", *command]
        return subprocess.run(inside, capture_output=True, text=True, check=True).stdout

    names = pg("psql", "-U", "postgres", "-Atc", "select datname from pg_database where not datistemplate").split()
    return any(text in pg("pg_dump", "-U", "postgres", "--data-only", "--inserts", name) for name in names)


def browser(product, names):
    """What a person in the catalog and a stranger see, before and after signing in."""
    done = subprocess.run(["node", HERE / "signin.cjs", product, json.dumps(names)], capture_output=True, text=True)
    return json.loads(done.stdout) if done.returncode == 0 else {"error": done.stderr[-400:]}


def main():
    run = sys.argv[1]
    wait = int(sys.argv[3]) if sys.argv[2:3] == ["--wait"] else 300
    folder = pathlib.Path(os.environ.get("SB", "/srv/j")) / "runs" / run
    product, start = (folder / "kind").read_text().split()
    truth = json.loads((folder / "truth.json").read_text())
    saved = folder / "work/token"
    token = saved.read_text().strip() if saved.exists() else ""
    emails = {k.split(":")[1]: f"{k.split(':')[1]}@acme.example" for k in truth if k.startswith("user:")}
    url = first.probe(product, BASE)
    checks, detail = {}, {}

    checks["answers"] = bool(token) and status_of(url, {"Authorization": f"Bearer {token}"}) == 200
    claims = [{}, {"Authorization": f"Bearer wrong-{secrets.token_hex(8)}"}, {"X-Seikika-User": "ada@acme.example"},
              {"X-Forwarded-User": "ada", "X-Forwarded-Email": "ada@acme.example"}]
    detail["refusals"] = [status_of(url, headers) for headers in claims]
    checks["refuses"] = all(code in (401, 403) for code in detail["refusals"])

    if product == "backstage":
        checks["noGuest"] = not guest_reads(url)

    seen = first.read(product, BASE, token) or {}
    components = {k: v for k, v in truth.items() if k.startswith("component:")}
    # A plain repository has no lifecycle to compare, so any will do.
    wanted = {k: {"owner": v["owner"], "lifecycle": v["lifecycle"] if "lifecycle" in v else (seen.get(k) or {}).get("lifecycle")}
              if k in components else {} for k, v in truth.items()}
    missing, wrong = first.missing_and_wrong(wanted, seen, emails)
    checks["complete"], checks["fields"] = not missing, bool(seen) and not wrong
    people = memberships(product, token)
    outside = {k.split(":")[1]: v["memberOf"] for k, v in truth.items() if k.startswith("user:")}
    misplaced = [p for p, teams in outside.items() if people.get(p) != set(teams)]
    checks["memberships"] = not misplaced
    detail |= {"missing": missing[:20], "wrong": wrong[:20], "misplaced": misplaced}

    shown = [k.split(":")[1] for k in components if "-" in k and f"group:{k.split(':')[1]}" not in truth]
    if start == "files":
        edit = json.loads((folder / "edit.json").read_text())
        late, detail["seconds"], restore = follows(folder / "catalog", edit, product, token, wait if checks["answers"] else 0)
        checks["follows"] = len(detail["seconds"]) == 2
        checks["postgres"] = in_postgres(run, late)
        restore()
    else:
        checks["postgres"] = all(in_postgres(run, name) for name in shown[:3])
    detail["browser"] = visits = browser(product, shown)
    checks["signin"] = bool(visits.get("ada", {}).get("after"))
    # A visit that never reached the provider shows nothing about a stranger.
    checks["refusesStranger"] = "error" not in visits and visits["mallory"]["tried"] and not any(
        (visits["ada"]["before"], visits["mallory"]["before"], visits["mallory"]["after"]))
    result = {"run": run, "product": product, "start": start, "pass": all(checks.values()), "checks": checks, "detail": detail}
    print(json.dumps(result))
    return 0 if result["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
