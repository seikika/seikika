#!/usr/bin/env python3
"""Federation across portals that store their data differently: the acceptance cases.

examples/federated-storage is a company whose children keep their portals in Postgres, in a
SQLite file behind a store adapter, in a git repository and in an object-store bucket. This
script runs all of it for real (Postgres 16, OpenFGA, four `seikika serve` processes, git and
the adapters) and checks the edges of authorization, freshness, accuracy, performance and
operations. Each case prints PASS or FAIL with what it measured; any FAIL exits 1.

Needs: target/debug/seikika (cargo build -p seikika-cli; SEIKIKA_BIN names another build), Postgres 16 binaries (PGBIN, default
/usr/lib/postgresql/16/bin), SEIKIKA_OPENFGA_BIN, git and python3. Ports 18081-18085 must be free.
"""

import argparse
import functools
import json
import os
import re
import secrets
import shutil
import signal
import socket
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN = Path(os.environ.get("SEIKIKA_BIN", ROOT / "target" / "debug" / "seikika"))
PGBIN = Path(os.environ.get("PGBIN", "/usr/lib/postgresql/16/bin"))
PORTS = {"payments": 18081, "data": 18082, "division": 18083, "company": 18084, "fleet": 18085}
RUNAS = ["runuser", "-u", "postgres", "--"] if os.geteuid() == 0 else []

RESULTS = []


def now_rfc3339(offset=0):
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(time.time() + offset))


def token():
    return "tbx_" + secrets.token_hex(24)


def case(name, layer):
    """Run a case function, record PASS/FAIL with its measurements."""

    def wrap(fn):
        @functools.wraps(fn)
        def run(*args):
            started = time.monotonic()
            try:
                detail = fn(*args) or ""
                RESULTS.append((layer, name, "PASS", detail, time.monotonic() - started))
            except AssertionError as e:
                RESULTS.append((layer, name, "FAIL", str(e), time.monotonic() - started))
            except Exception as e:  # a crashed case is a failed case
                RESULTS.append((layer, name, "FAIL", f"{type(e).__name__}: {e}", time.monotonic() - started))
            status = RESULTS[-1]
            print(f"{status[2]}  [{layer}] {name}: {status[3]} ({status[4]:.1f}s)", flush=True)

        return run

    return wrap


def free(port):
    """Whether a server can bind it. A closed connection holds its port for a minute, and answers
    nobody, so binding is the only test."""
    with socket.socket() as s:
        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try:
            s.bind(("127.0.0.1", port))
        except OSError:
            return False
        return True


def http(method, url, token=None, body=None, headers=None, timeout=10):
    """Returns (status, headers, bytes)."""
    request = urllib.request.Request(url, method=method, data=body)
    if token:
        request.add_header("Authorization", f"Bearer {token}")
    for k, v in (headers or {}).items():
        request.add_header(k, v)
    try:
        with urllib.request.urlopen(request, timeout=timeout) as r:
            return r.status, dict(r.headers), r.read()
    except urllib.error.HTTPError as e:
        return e.code, dict(e.headers), e.read()


def report(portal, token):
    status, headers, body = http("GET", f"http://127.0.0.1:{PORTS[portal]}/v1/views/report?partial=true", token)
    assert status == 200, f"{portal} report: HTTP {status} {body[:200]!r}"
    return json.loads(body), headers


def child(rep, key):
    return next((c for c in rep.get("children", []) if c.get("key") == key), None)


def services(rep):
    return sorted(rep.get("catalog", {}).get("Service", []))


def wait(predicate, timeout=30, every=0.2, what="condition"):
    deadline = time.monotonic() + timeout
    last = None
    while time.monotonic() < deadline:
        try:
            last = predicate()
            if last:
                return last
        except (AssertionError, OSError, KeyError, TypeError, ValueError) as e:
            last = e
        time.sleep(every)
    raise AssertionError(f"timed out after {timeout}s waiting for {what} (last: {str(last)[:300]})")


class World:
    def __init__(self, work, keep):
        self.work = work
        self.keep = keep
        self.fed = work / "fed"
        self.procs = {}
        self.tokens = {u: token() for u in [
            "pay-admin", "alice", "division-reader", "company-reader", "data-admin",
            "div-admin", "cto", "dana", "erin", "gitlab", "idp", "lapsed-reader"]}
        # The division reads payments with a token limited to the report that expires in three
        # days, so the division warns; one more token already expired.
        self.limits = {"division-reader": f";scope=report:read;expires={now_rfc3339(3 * 86400)}",
                       "lapsed-reader": f";scope=report:read;expires={now_rfc3339(-60)}"}
        self.pg_port = None

    # --- processes -----------------------------------------------------------------------------
    def start_postgres(self):
        pgdir = self.work / "pg"
        pgdir.mkdir()
        if RUNAS:
            shutil.chown(pgdir, "postgres")
            os.chmod(self.work, 0o755)
        # Below the ports Linux gives to outgoing connections.
        self.pg_port = next(p for p in range(25440, 25500) if free(p))
        subprocess.run([*RUNAS, PGBIN / "initdb", "-A", "trust", "-U", "postgres", "-D", pgdir / "data"],
                       check=True, stdout=subprocess.DEVNULL)
        self.pg("start")
        self.psql("postgres", "CREATE DATABASE payments")

    def pg(self, action):
        pgdir = self.work / "pg"
        args = [*RUNAS, PGBIN / "pg_ctl", "-D", pgdir / "data", "-w", "-m", "fast"]
        if action == "start":
            args += ["-o", f"-p {self.pg_port} -k {pgdir} -c listen_addresses=127.0.0.1", "-l", pgdir / "log"]
        subprocess.run([*args, action], check=True, stdout=subprocess.DEVNULL)

    def db_url(self, db="payments"):
        return f"postgres://postgres@127.0.0.1:{self.pg_port}/{db}"

    def psql(self, db, sql):
        return subprocess.run(["psql", self.db_url(db), "-Atqc", sql], check=True, capture_output=True,
                              text=True).stdout

    def pats(self, *users):
        return ",".join(f"{u}={self.tokens[u]}{self.limits.get(u, '')}" for u in users)

    def serve(self, name, env, args=(), fixtures=False):
        log = open(self.work / f"{name}.log", "ab")
        base = {k: v for k, v in os.environ.items() if k in ("PATH", "HOME", "LANG", "SEIKIKA_OPENFGA_BIN")}
        base.update({
            "SEIKIKA_AUTH_MODE": "token",
            "SEIKIKA_STATE_DIR": str(self.work / "state" / name),
            "SEIKIKA_CONNECTOR_TOKENS": f"gitlab={self.tokens['gitlab']},idp={self.tokens['idp']}",
            "RUST_LOG": "warn",
        })
        base.update(env)
        cmd = [BIN, "serve", self.fed / name, "--listen", f"127.0.0.1:{PORTS[name]}", *args]
        if fixtures:
            cmd.append("--fixtures")
        self.procs[name] = subprocess.Popen(cmd, env=base, stdout=log, stderr=log, cwd=self.fed / name)
        wait(lambda: http("GET", f"http://127.0.0.1:{PORTS[name]}/readyz")[0] == 200, 60,
             what=f"{name} ready (log {self.work / (name + '.log')})")

    def stop(self, name, sig=signal.SIGTERM):
        proc = self.procs.pop(name)
        proc.send_signal(sig)
        proc.wait(30)

    def close(self):
        for name in list(self.procs):
            self.stop(name)
        if self.pg_port:
            try:
                self.pg("stop")
            except subprocess.CalledProcessError:
                pass

    # --- data ----------------------------------------------------------------------------------
    def ingest(self, portal, connector, records):
        body = "\n".join(json.dumps(r) for r in records).encode()
        status, _, out = http("POST", f"http://127.0.0.1:{PORTS[portal]}/v1/ingest", self.tokens[connector], body,
                              {"content-type": "application/x-ndjson"})
        assert status in (200, 202), f"ingest {portal}: HTTP {status} {out[:200]!r}"
        return json.loads(out or b"{}")

    @staticmethod
    def project(path, team, coverage=90, restricted=False, observed=None):
        return {"type": "record", "kind": "project", "externalId": f"gitlab:{path}",
                "data": {"path": path, "team": team, "restricted": restricted, "coverage": coverage},
                "observed_at": observed or now_rfc3339()}

    @staticmethod
    def group(slug, members, observed=None):
        return {"type": "record", "kind": "group", "externalId": f"idp:{slug}",
                "data": {"slug": slug, "title": slug, "members": members}, "observed_at": observed or now_rfc3339()}

    def offline_report(self, portal):
        out = self.work / f"report-{portal}-{time.monotonic_ns()}"
        subprocess.run([BIN, "report", self.fed / portal, "--fixtures", "-o", "web", "--out", out], check=True,
                       capture_output=True)
        return (out / "report.json").read_bytes()

    def git(self, *args):
        return subprocess.run(["git", "-C", self.fed / "platform-repo", *args], check=True, capture_output=True,
                              text=True).stdout.strip()

    def publish_platform(self, message):
        target = self.fed / "platform-repo" / ".seikika" / "report.json"
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(self.offline_report("platform"))
        self.git("add", "-A")
        self.git("-c", "user.name=ci", "-c", "user.email=ci@example.invalid", "commit", "-qm", message)
        return self.git("rev-parse", "HEAD")

    # --- setup ---------------------------------------------------------------------------------
    def setup(self):
        shutil.copytree(ROOT / "examples" / "federated-storage", self.fed)
        self.start_postgres()
        (self.fed / "platform-repo").mkdir()
        self.git("init", "-q", "-b", "main")
        self.platform_v1 = self.publish_platform("platform report 1")
        bucket = self.fed / "ml-bucket"
        bucket.mkdir()
        (bucket / "report.json").write_bytes(self.offline_report("ml"))
        # Payments: Postgres and OpenFGA on the tuple view.
        self.serve("payments", {"DATABASE_URL": self.db_url(), "SEIKIKA_PATS": self.pats(
            "pay-admin", "alice", "division-reader", "lapsed-reader")})
        self.ingest("payments", "idp", [self.group("payments", ["alice"])])
        self.ingest("payments", "gitlab", [
            self.project("pay/checkout", "payments", 92),
            self.project("pay/refunds", "payments", 55),
            self.project("pay/ledger", "payments", 97, restricted=True)])
        # Data: inputs in SQLite behind the reference adapter.
        adapter = self.fed / "adapters" / "sqlite_store.py"
        self.data_store = f"python3 {adapter} {self.work / 'data.sqlite'}"
        self.serve("data", {"SEIKIKA_STORE_COMMAND": self.data_store, "SEIKIKA_PATS": self.pats(
            "data-admin", "company-reader")})
        self.ingest("data", "idp", [self.group("data", ["dana"])])
        self.ingest("data", "gitlab", [self.project("data/warehouse", "data", 81)])
        # Division (memory) reads payments; company (memory) reads everything.
        self.serve("division", {"PAYMENTS_READ_TOKEN": self.tokens["division-reader"],
                                "SEIKIKA_PATS": self.pats("div-admin", "company-reader")})
        self.serve("company", {"DIVISION_READ_TOKEN": self.tokens["company-reader"],
                               "DATA_READ_TOKEN": self.tokens["company-reader"],
                               "SEIKIKA_PATS": self.pats("cto", "dana", "erin")}, fixtures=True)
        wait(lambda: all(child(report("company", self.tokens["cto"])[0], k).get("report")
                         for k in ("division", "platform", "data", "ml")), 60, what="company reads all four")


# --- cases ---------------------------------------------------------------------------------------

def nested_services(entry):
    return services(entry["report"])


@case("a child's policy is the ceiling: what payments hides from its reader never reaches the division", "auth")
def child_ceiling(w):
    own, _ = report("payments", w.tokens["alice"])
    seen_by_owner = services(own)
    division, _ = report("division", w.tokens["div-admin"])
    payments = child(division, "payments")
    seen_above = nested_services(payments)
    assert "service:pay/ledger" in seen_by_owner, seen_by_owner
    assert "service:pay/ledger" not in seen_above, seen_above
    assert "service:pay/checkout" in seen_above, seen_above
    assert "pay/ledger" not in json.dumps(division), "the restricted id leaks somewhere in the division's report"
    return f"owner sees {len(seen_by_owner)} services; the division, even its admin, sees {seen_above}"


@case("owner-only rule details stay with the owner across the boundary", "auth")
def details_redacted(w):
    own, _ = report("payments", w.tokens["alice"])
    division, _ = report("division", w.tokens["div-admin"])
    up = child(division, "payments")["report"]
    mine = own["scores"]["baseline"]["service:pay/refunds"]
    theirs = up["scores"]["baseline"]["service:pay/refunds"]
    assert "rules" in mine and "rules" not in theirs, (mine, theirs)
    assert theirs["level"] == mine["level"], (mine, theirs)
    return f"owner sees level {mine['level']} and rules {mine['rules']}; the division sees level {theirs['level']} only"


@case("the parent decides who sees each source: public, members, a group, admins", "auth")
def parent_audience(w):
    def keys(user):
        return sorted(c["key"] for c in report("company", w.tokens[user])[0]["children"])

    seen = {user: keys(user) for user in ("erin", "dana", "cto")}
    assert seen["erin"] == ["division", "platform"], seen
    assert seen["dana"] == ["data", "division", "platform"], seen
    assert seen["cto"] == ["data", "division", "ml", "platform"], seen
    status, _, _ = http("GET", f"http://127.0.0.1:{PORTS['company']}/v1/views/report")
    assert status == 401, f"anonymous read: HTTP {status}"
    return "; ".join(f"{u}: {', '.join(k)}" for u, k in seen.items()) + "; anonymous: 401"


@case("a parent's read token can read and nothing else", "auth")
def reader_cannot_write(w):
    url = f"http://127.0.0.1:{PORTS['payments']}"
    reader = w.tokens["division-reader"]
    put = http("PUT", f"{url}/v1/entities/service:pay~1checkout/native/coverage", reader, b'{"value": 100}',
               {"content-type": "application/json"})[0]
    ingest = http("POST", f"{url}/v1/ingest", reader, b"[]")[0]
    refresh = http("POST", f"{url}/v1/entities/service:pay~1checkout/refresh", reader)[0]
    assert put in (403, 404, 405) and ingest == 401, (put, ingest, refresh)
    return f"native write {put}, ingest {ingest}, refresh {refresh}"


@case("a scoped read token reads the report only, names its expiry, and the parent warns before it lapses", "auth")
def scoped_token(w):
    url = f"http://127.0.0.1:{PORTS['payments']}"
    reader, lapsed = w.tokens["division-reader"], w.tokens["lapsed-reader"]
    status, headers, _ = http("GET", f"{url}/v1/views/report?partial=true", reader)
    expires = headers.get("seikika-token-expires")
    assert status == 200 and expires, (status, headers)
    elsewhere = {path: http("GET", f"{url}{path}", reader) for path in (
        "/v1/entities/service:pay~1checkout", "/v1/entities/service:pay~1checkout/graph", "/v1/views/home",
        "/v1/scorecards")}
    elsewhere["/mcp"] = http("POST", f"{url}/mcp", reader, json.dumps(
        {"jsonrpc": "2.0", "id": 1, "method": "tools/list"}).encode(), {"content-type": "application/json"})
    for path, (code, _, body) in elsewhere.items():
        assert code == 403 and b"insufficient-scope" in body, (path, code, body[:200])
    code, _, body = http("GET", f"{url}/v1/views/report", lapsed)
    assert code == 401 and b"token-expired" in body, (code, body[:200])
    created = subprocess.run([BIN, "token", "create", "--user", "division", "--scope", "report:read",
                              "--expires-in", "1h", "--database-url", w.db_url()], capture_output=True, text=True)
    assert created.returncode == 0, f"token create: {created.stderr.strip()}"
    issued = created.stdout.split()[-1]
    stored = [http("GET", f"{url}{path}", issued)[0] for path in ("/v1/views/report", "/v1/views/home")]
    assert stored == [200, 403], f"a stored report:read token: {stored}"
    source = child(report("division", w.tokens["div-admin"])[0], "payments")["source"]
    assert source.get("tokenExpires") == expires and "expires" in source.get("warning", ""), source
    return (f"report 200 (expires {expires}); {len(elsewhere)} other reads and MCP 403 insufficient-scope; lapsed token 401 "
            f"token-expired; a stored scoped token: report {stored[0]}, home {stored[1]}; the division warns: {source['warning']!r}")


@case("a child that revokes the company's reader takes its data back; the other sources stay", "auth")
def child_revokes(w):
    w.stop("data")
    w.serve("data", {"SEIKIKA_STORE_COMMAND": w.data_store, "SEIKIKA_PATS": w.pats("data-admin")})
    entry = wait(lambda: (lambda c: c if "401" in c["source"].get("error", "") else None)(
        child(report("company", w.tokens["cto"])[0], "data")), 30, what="a 401 on data")
    others = [c for c in report("company", w.tokens["cto"])[0]["children"] if c["key"] != "data"]
    assert "report" not in entry and entry["source"]["status"] == "unavailable", entry
    assert all(c.get("report") and not c["source"].get("error") for c in others), others
    w.stop("data")
    w.serve("data", {"SEIKIKA_STORE_COMMAND": w.data_store, "SEIKIKA_PATS": w.pats("data-admin", "company-reader")})
    wait(lambda: child(report("company", w.tokens["cto"])[0], "data").get("report"), 30, what="data back")
    return f"data: {entry['source']['error']!r}, publication withdrawn; {len(others)} siblings untouched; restored"


@case("a group change in the company takes a source away from a person", "auth")
def parent_revokes(w):
    def keys(user):
        return sorted(c["key"] for c in report("company", w.tokens[user])[0]["children"])

    assert "data" in keys("dana")
    t0 = time.monotonic()
    w.ingest("company", "idp", [w.group("data-leads", [])])
    wait(lambda: "data" not in keys("dana"), 20, 0.1, what="dana to lose data")
    took = time.monotonic() - t0
    w.ingest("company", "idp", [w.group("data-leads", ["dana"])])
    wait(lambda: "data" in keys("dana"), 20, 0.1, what="dana to regain data")
    return f"removed from data-leads: data gone from dana's view in {took:.2f}s; restored after"


@case("an offline company report carries, and reads, only its public sources", "auth")
def offline_public(w):
    env = {k: v for k, v in os.environ.items() if not k.endswith("_READ_TOKEN")}
    env["SEIKIKA_STATE_DIR"] = str(w.work / "state" / "offline")
    out = w.work / "company-offline"
    run = subprocess.run([BIN, "report", w.fed / "company", "--fixtures", "-o", "web", "--out", out], env=env,
                         capture_output=True, text=True, cwd=w.fed / "company")
    assert run.returncode in (0, 1), run.stderr[-400:]
    rep = json.loads((out / "report.json").read_text())
    keys = sorted(c["key"] for c in rep["children"])
    assert keys == ["platform"], keys
    assert "token variable" not in run.stderr and "18083" not in run.stderr, run.stderr[-400:]
    return f"children {keys}; the url, group and admin sources were neither published nor fetched"


@case("each publication says which store it came from", "operations")
def store_kinds(w):
    rep, _ = report("company", w.tokens["cto"])
    stores = {c["key"]: c["report"].get("publication", {}).get("store", "none (report file)") for c in rep["children"]}
    payments = child(child(rep, "division")["report"], "payments")["report"]["publication"]["store"]
    assert stores["data"] == "exec" and stores["division"] == "memory" and payments == "postgres", (stores, payments)
    return f"{stores}; payments under the division: {payments}"


@case("a token over plain HTTP to another host is refused at validate", "auth")
def insecure_url(w):
    manifest = w.fed / "company" / "insecure.yaml"
    text = (w.fed / "company" / "seikika.yaml").read_text().replace("http://127.0.0.1:18083", "http://division.internal:8080")
    manifest.write_text(text)
    out = subprocess.run([BIN, "validate", manifest], capture_output=True, text=True)
    manifest.unlink()
    assert out.returncode != 0 and "source.insecure" in out.stdout + out.stderr, out.stdout + out.stderr
    return "seikika validate: source.insecure"


@case("a change in Postgres reaches the division and then the company", "freshness")
def propagation(w):
    marker = f"pay/new-{secrets.token_hex(3)}"
    t0 = time.monotonic()
    w.ingest("payments", "gitlab", [w.project(marker, "payments", 90)])
    sid = f"service:{marker}"
    wait(lambda: sid in services(report("payments", w.tokens["alice"])[0]), 20, 0.05, what="payments")
    t1 = time.monotonic()
    wait(lambda: sid in nested_services(child(report("division", w.tokens["div-admin"])[0], "payments")), 30, 0.1,
         what="division")
    t2 = time.monotonic()
    wait(lambda: sid in json.dumps(child(report("company", w.tokens["cto"])[0], "division")), 30, 0.1, what="company")
    t3 = time.monotonic()
    assert t3 - t0 < 15, f"took {t3 - t0:.1f}s"
    return f"visible in payments {t1 - t0:.2f}s, division {t2 - t0:.2f}s, company {t3 - t0:.2f}s (refresh 2s per hop)"


@case("a new commit in the platform repository reaches the company", "freshness")
def git_commit(w):
    projects = w.fed / "platform" / "fixtures" / "gitlab.ndjson"
    projects.write_text(projects.read_text() + json.dumps(w.project("platform/cache", "platform", 70)) + "\n")
    t0 = time.monotonic()
    head = w.publish_platform("platform report 2")
    w.platform_v2 = head
    wait(lambda: child(report("company", w.tokens["cto"])[0], "platform")["source"].get("commit") == head, 20,
         what="the new commit")
    return f"commit {head[:8]} visible in {time.monotonic() - t0:.2f}s"


@case("the company's as-of is the oldest observation anywhere below it", "freshness")
def watermark(w):
    rep, _ = report("company", w.tokens["cto"])
    below = {c["key"]: c["source"].get("asOf") for c in rep["children"]}
    assert all(below.values()), below
    assert rep["publication"]["asOf"] == min(below.values()), (rep["publication"], below)
    erin, _ = report("company", w.tokens["erin"])
    return (f"as-of {rep['publication']['asOf']} = min of {below}; erin, who sees fewer sources, gets "
            f"{erin['publication']['asOf']}")


@case("old data shows as stale even when the read itself is fresh", "freshness")
def stale(w):
    w.ingest("data", "gitlab", [w.project("data/legacy", "data", 85, observed=now_rfc3339(-7200))])
    entry = wait(lambda: (lambda c: c if c["source"]["status"] == "stale" else None)(
        child(report("company", w.tokens["cto"])[0], "data")), 20, what="data stale")
    w.ingest("data", "gitlab", [w.project("data/legacy", "data", 85)])
    wait(lambda: child(report("company", w.tokens["cto"])[0], "data")["source"]["status"] == "fresh", 20,
         what="data fresh again")
    return f"stale at as-of {entry['source']['asOf']} (maxStaleness 1h); fresh after the record was observed again"


@case("a child that goes down keeps its last publication, says why, and recovers", "operations")
def child_down(w):
    before = child(report("company", w.tokens["cto"])[0], "data")
    w.stop("data")
    down = wait(lambda: (lambda c: c if c["source"].get("error") else None)(
        child(report("company", w.tokens["cto"])[0], "data")), 20, what="an error on data")
    assert down["report"] == before["report"], "the last publication was dropped"
    w.serve("data", {"SEIKIKA_STORE_COMMAND": w.data_store, "SEIKIKA_PATS": w.pats("data-admin", "company-reader")})
    up = wait(lambda: (lambda c: c if not c["source"].get("error") else None)(
        child(report("company", w.tokens["cto"])[0], "data")), 30, what="data recovered")
    same_epoch = up["source"].get("epoch") == before["source"].get("epoch") and not up["source"].get("resets")
    assert same_epoch, (before["source"], up["source"])
    return (f"while down: {down['source']['error']!r}; after restart the SQLite store kept epoch "
            f"{up['source']['epoch']} at input version {up['source'].get('inputVersion')}")


@case("a force-push back to an older commit is refused and the newer report kept", "accuracy")
def git_rewind(w):
    w.git("reset", "-q", "--hard", w.platform_v1)
    entry = wait(lambda: (lambda c: c if "rewound" in c["source"].get("error", "") else None)(
        child(report("company", w.tokens["cto"])[0], "platform")), 20, what="a rewound error")
    assert entry["source"]["commit"] == w.platform_v2, entry["source"]
    w.git("reset", "-q", "--hard", w.platform_v2)
    wait(lambda: not child(report("company", w.tokens["cto"])[0], "platform")["source"].get("error"), 20,
         what="the error to clear")
    return entry["source"]["error"][:90]


@case("a memory child that restarts is a reset, not a rollback", "accuracy")
def memory_reset(w):
    before = child(report("company", w.tokens["cto"])[0], "division")["source"]
    w.stop("division")
    w.serve("division", {"PAYMENTS_READ_TOKEN": w.tokens["division-reader"],
                         "SEIKIKA_PATS": w.pats("div-admin", "company-reader")})
    after = wait(lambda: (lambda s: s if s.get("epoch") != before.get("epoch") and s.get("resets") else None)(
        child(report("company", w.tokens["cto"])[0], "division")["source"]), 30, what="a reset")
    assert not after.get("error"), after
    return f"epoch {before['epoch'][:20]}… → {after['epoch'][:20]}…, resets {after['resets']}, no error"


@case("a parent killed while its child is down comes back with the child's last publication", "operations")
def parent_restart(w):
    division = {"PAYMENTS_READ_TOKEN": w.tokens["division-reader"], "SEIKIKA_PATS": w.pats("div-admin", "company-reader")}
    before = child(report("division", w.tokens["div-admin"])[0], "payments")
    w.stop("payments")
    w.stop("division", signal.SIGKILL)
    started = time.monotonic()
    w.serve("division", division)
    back = wait(lambda: (lambda c: c if c["source"].get("error") else None)(
        child(report("division", w.tokens["div-admin"])[0], "payments")), 20, what="the outage seen after restart")
    served_in = time.monotonic() - started
    assert back.get("digest") == before["digest"] and back.get("report") == before["report"], back.get("error")
    assert back["source"]["inputVersion"] == before["source"]["inputVersion"], back["source"]
    remembered = list((w.work / "state" / "division").rglob("publications/*"))
    w.serve("payments", {"DATABASE_URL": w.db_url(), "SEIKIKA_PATS": w.pats(
        "pay-admin", "alice", "division-reader", "lapsed-reader")})
    up = wait(lambda: (lambda c: c if not c["source"].get("error") else None)(
        child(report("division", w.tokens["div-admin"])[0], "payments")), 30, what="payments recovered")
    assert not up["source"].get("resets"), up["source"]
    return (f"after SIGKILL and restart, the division served payments' input version "
            f"{back['source']['inputVersion']} from {len(remembered)} remembered file(s) within {served_in:.1f}s, "
            f"with the error {back['source']['error']!r}; recovered with no reset")


@case("restoring Postgres from a backup in place is refused as a rollback until it catches up", "accuracy")
def pg_restore(w):
    dump = w.work / "payments.sql"
    subprocess.run(["pg_dump", w.db_url(), "--schema=seikika", "-f", dump], check=True)
    old = child(report("division", w.tokens["div-admin"])[0], "payments")["source"]["inputVersion"]
    for i in range(3):
        w.ingest("payments", "gitlab", [w.project(f"pay/after-backup-{i}", "payments", 90)])
    newer = wait(lambda: (lambda s: s if s["inputVersion"] >= old + 3 else None)(
        child(report("division", w.tokens["div-admin"])[0], "payments")["source"]), 20, what="newer version")
    w.stop("payments")
    w.psql("payments", "DROP SCHEMA seikika CASCADE")
    subprocess.run(["psql", w.db_url(), "-q", "-f", dump], check=True, capture_output=True)
    w.serve("payments", {"DATABASE_URL": w.db_url(), "SEIKIKA_PATS": w.pats("pay-admin", "alice", "division-reader", "lapsed-reader")})
    refused = wait(lambda: (lambda s: s if "rewound" in s.get("error", "") else None)(
        child(report("division", w.tokens["div-admin"])[0], "payments")["source"]), 30, what="a rewound error")
    assert refused["inputVersion"] == newer["inputVersion"], refused
    for i in range(4):
        w.ingest("payments", "gitlab", [w.project(f"pay/after-restore-{i}", "payments", 90)])
    caught = wait(lambda: (lambda s: s if not s.get("error") else None)(
        child(report("division", w.tokens["div-admin"])[0], "payments")["source"]), 30, what="caught up")
    return (f"kept version {refused['inputVersion']} while the restored store published {old}; accepted "
            f"{caught['inputVersion']} once it passed")


@case("a broken object in the bucket leaves the last good report in place", "accuracy")
def bad_object(w):
    bucket = w.fed / "ml-bucket"
    (bucket / "report.json.2").write_text("{ not json")
    entry = wait(lambda: (lambda c: c if c["source"].get("error") else None)(
        child(report("company", w.tokens["cto"])[0], "ml")), 20, what="an ml error")
    assert entry.get("report"), entry
    (bucket / "report.json.2").unlink()
    return entry["source"]["error"]


@case("an unchanged report costs a 304 and no body", "performance")
def conditional(w):
    url = f"http://127.0.0.1:{PORTS['division']}/v1/views/report?partial=true"
    status, headers, body = http("GET", url, w.tokens["company-reader"])
    etag = headers.get("ETag") or headers.get("etag")
    timings = []
    for _ in range(20):
        t = time.monotonic()
        again, _, rest = http("GET", url, w.tokens["company-reader"], headers={"If-None-Match": etag})
        timings.append(time.monotonic() - t)
        assert again == 304 and not rest, again
    other, _, _ = http("GET", url, w.tokens["div-admin"], headers={"If-None-Match": etag})
    assert other == 200, "another principal must not match this principal's ETag"
    return (f"{len(body):,} bytes on the first read; 304 with no body after, median "
            f"{statistics.median(timings) * 1000:.1f} ms; another principal's ETag differs")


def synthetic(base, portal, services):
    """A child report with `services` services, built from a real one."""
    rep = json.loads(json.dumps(base))
    rep["portal"] = portal
    template = rep["entities"]["service:platform/ci"]
    score = rep["scores"]["baseline"]["service:platform/ci"]
    rep["catalog"]["Service"] = []
    for i in range(services):
        sid = f"service:{portal}/s{i}"
        rep["catalog"]["Service"].append(sid)
        rep["entities"][sid] = dict(template, id=sid)
        rep["scores"]["baseline"][sid] = score
    return rep


PROBE = ("import os, json; leaked = [k for k in ('DIVISION_READ_TOKEN', 'SEIKIKA_PATS', 'SEIKIKA_CONNECTOR_TOKENS') "
         "if k in os.environ]; print(json.dumps({'portal': 'probe', 'leaked': leaked, "
         "'declared': os.environ.get('PROBE_ALLOWED'), 'catalog': {}, 'scorecards': {}, 'scores': {}}))")


@case("a summary read names each child without its report; the full report is one read away", "performance")
def summary_read(w):
    url = f"http://127.0.0.1:{PORTS['company']}/v1/views/report"
    cto = w.tokens["cto"]
    _, _, full = http("GET", f"{url}?partial=true", cto)
    status, headers, short = http("GET", f"{url}?partial=true&children=summary", cto)
    assert status == 200, status
    summary = json.loads(short)
    for entry in summary["children"]:
        assert "report" not in entry and entry["summary"].get("publication"), entry
    again = http("GET", f"{url}?partial=true&children=summary", cto, headers={"If-None-Match": headers["etag"]})[0]
    assert again == 304, again
    whole = child(json.loads(full), "division")
    status, _, one = http("GET", f"{url}/children/division", cto)
    assert status == 200 and json.loads(one)["digest"] == whole["digest"], (status, one[:200])
    hidden = http("GET", f"{url}/children/data", w.tokens["erin"])[0]
    assert hidden == 404, f"erin, outside data-leads, read the data child: {hidden}"
    bad = http("GET", f"{url}?children=some", cto)[0]
    assert bad == 400, bad
    return (f"full {len(full):,} bytes, summary {len(short):,} bytes ({len(summary['children'])} children), "
            f"304 when unchanged; children/division {len(one):,} bytes with the same digest; "
            f"a child outside erin's audience is 404")


@case("sixty large children of every transport: read, composed and served", "performance")
def fan_out(w):
    fleet = w.fed / "fleet"
    fleet.mkdir()
    base = json.loads(w.offline_report("platform"))
    sources = {}
    child_bytes = 0
    for i in range(60):
        body = json.dumps(synthetic(base, f"child-{i}", 400))
        child_bytes += len(body)
        (fleet / f"c{i}.json").write_text(body)
        sources[f"c{i}"] = ({"title": f"Child {i}", "path": f"c{i}.json", "refresh": "1s"} if i % 3 else
                            {"title": f"Child {i}", "command": ["cat", f"c{i}.json"], "refresh": "1s"} if i % 2 else
                            {"title": f"Child {i}", "git": "../platform-repo", "path": ".seikika/report.json",
                             "refresh": "1s"})
    sources["remote"] = {"title": "Remote git", "git": (w.fed / "platform-repo").as_uri(),
                         "path": ".seikika/report.json", "ref": "main"}
    sources["probe"] = {"title": "Probe", "command": ["python3", "-c", PROBE], "env": ["PROBE_ALLOWED"]}
    shutil.copy(w.fed / "company" / "fixtures" / "idp.ndjson", fleet / "idp.ndjson")
    company = (w.fed / "company" / "seikika.yaml").read_text()
    head = company.split("federation:")[0].replace("name: company", "name: fleet")
    authz = company.split("authz:")[1].replace("portal:company", "portal:fleet")
    (fleet / "seikika.yaml").write_text(head + "federation:\n  reportSources: " + json.dumps(sources) +
                                        "\nauthz:" + authz)
    t0 = time.monotonic()
    w.serve("fleet", {"SEIKIKA_PATS": w.pats("cto"), "DIVISION_READ_TOKEN": "must-not-leak",
                      "PROBE_ALLOWED": "yes"})
    rep = wait(lambda: (lambda r: r if sum(1 for c in r["children"] if c.get("report")) == 62 else None)(
        report("fleet", w.tokens["cto"])[0]), 90, 0.2, what="sixty-two children")
    ready = time.monotonic() - t0
    probe = child(rep, "probe")["report"]
    assert probe["leaked"] == [] and probe["declared"] == "yes", probe
    assert child(rep, "remote")["source"]["commit"] == w.platform_v2, child(rep, "remote")["source"]
    timings, size = [], 0
    for _ in range(10):
        t = time.monotonic()
        status, _, body = http("GET", f"http://127.0.0.1:{PORTS['fleet']}/v1/views/report?partial=true",
                               w.tokens["cto"], timeout=60)
        timings.append(time.monotonic() - t)
        size = len(body)
    rss = int(Path(f"/proc/{w.procs['fleet'].pid}/status").read_text().split("VmRSS:")[1].split()[0]) // 1024
    w.stop("fleet")
    return (f"60 children x 400 services ({child_bytes / 1e6:.1f} MB) plus a remote git clone and a probe, all "
            f"accepted {ready:.1f}s after start; composed report {size / 1e6:.1f} MB, median "
            f"{statistics.median(timings) * 1000:.0f} ms, max {max(timings) * 1000:.0f} ms; server RSS {rss} MB; "
            f"the command saw none of the server's credentials and only its declared variable")


@case("an oversize publication is refused without reading it all", "performance")
def oversize(w):
    bucket = w.fed / "ml-bucket"
    with open(bucket / "report.json.3", "w") as f:
        f.write('{"portal": "ml", "catalog": {}, "scorecards": {}, "scores": {}, "pad": "')
        f.write("x" * (17 * 1024 * 1024))
        f.write('"}')
    entry = wait(lambda: (lambda c: c if "16 MiB" in c["source"].get("error", "") else None)(
        child(report("company", w.tokens["cto"])[0], "ml")), 30, what="an oversize error")
    (bucket / "report.json.3").unlink()
    return entry["source"]["error"]


@case("when Postgres stops, payments answers 503 at once and the division keeps its last publication", "operations")
def pg_outage(w):
    before = child(report("division", w.tokens["div-admin"])[0], "payments")
    w.pg("stop")
    try:  # Postgres comes back even if this case fails, so the cases after it don't fail too
        t = time.monotonic()
        try:
            answer, headers, _ = http("GET", f"http://127.0.0.1:{PORTS['payments']}/v1/views/report?partial=true",
                                      w.tokens["alice"], timeout=10)
            retry = {k.lower(): v for k, v in headers.items()}.get("retry-after")
        except OSError as e:
            answer, retry = f"no answer ({type(e).__name__})", None
        waited = time.monotonic() - t
        assert answer == 503 and retry and waited < 4, \
            f"payments answered {answer} (Retry-After {retry}) after {waited:.1f}s, not a prompt 503"
        during = wait(lambda: (lambda c: c if c["source"].get("error") else None)(
            child(report("division", w.tokens["div-admin"])[0], "payments")), 40, what="an error on payments")
        assert during["report"] == before["report"], "the division dropped the last publication"
    finally:
        w.pg("start")
    w.ingest("payments", "gitlab", [w.project("pay/after-outage", "payments", 90)])
    wait(lambda: "service:pay/after-outage" in nested_services(
        child(report("division", w.tokens["div-admin"])[0], "payments")), 40, what="recovery")
    return (f"payments during the outage: {answer} with Retry-After {retry} after {waited:.1f}s; the division kept its last "
            f"publication with error {during['source']['error'][:60]!r}, then recovered")


@case("the store adapter process dies and the next call starts it again", "operations")
def adapter_crash(w):
    pid = subprocess.run(["pgrep", "-f", re.escape(w.data_store)], capture_output=True, text=True).stdout.split()
    assert pid, "no adapter process"
    os.kill(int(pid[0]), signal.SIGKILL)
    w.ingest("data", "gitlab", [w.project("data/after-crash", "data", 90)])
    wait(lambda: "service:data/after-crash" in services(report("data", w.tokens["data-admin"])[0]), 20,
         what="the write after the crash")
    return "the first call after SIGKILL failed or retried; the ingest landed in the same SQLite file"


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--keep", action="store_true", help="keep the work directory")
    parser.add_argument("--out", type=Path, help="write the results as JSON")
    parser.add_argument("--only", help="comma-separated case functions to run, e.g. pg_outage,fan_out")
    args = parser.parse_args()
    missing = [p for p in PORTS.values() if not free(p)]
    if missing:
        sys.exit(f"ports in use: {missing}")
    if not os.environ.get("SEIKIKA_OPENFGA_BIN"):
        sys.exit("set SEIKIKA_OPENFGA_BIN to the openfga binary (scripts/ci-tools.sh installs it)")
    work = Path(tempfile.mkdtemp(prefix="seikika-fed-storage-"))
    world = World(work, args.keep)
    try:
        t0 = time.monotonic()
        world.setup()
        print(f"setup: 4 servers, Postgres, OpenFGA, git and two adapters in {time.monotonic() - t0:.1f}s", flush=True)
        for run in [child_ceiling, details_redacted, parent_audience, reader_cannot_write, scoped_token, child_revokes,
                    parent_revokes, offline_public, insecure_url, propagation, git_commit, watermark, stale,
                    store_kinds, conditional, child_down, git_rewind, memory_reset, parent_restart, bad_object, oversize,
                    pg_restore, pg_outage, adapter_crash, summary_read, fan_out]:
            if not args.only or run.__name__ in args.only.split(","):
                run(world)
    finally:
        world.close()
        if args.keep:
            print(f"work directory: {work}")
        else:
            shutil.rmtree(work, ignore_errors=True)
    if args.out:
        args.out.write_text(json.dumps([dict(zip(["layer", "case", "result", "detail", "seconds"], r))
                                        for r in RESULTS], indent=2) + "\n")
    failed = [r for r in RESULTS if r[2] != "PASS"]
    print(f"\n{len(RESULTS) - len(failed)} of {len(RESULTS)} cases pass")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
