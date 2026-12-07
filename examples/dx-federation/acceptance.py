#!/usr/bin/env python3
"""The DX federation example, run for real against stand-ins for DX Data Cloud and GitHub.

DX custom tables are Postgres tables in the `custom` schema of a DX Data Cloud database
(https://docs.getdx.com/custom-tables/). This script stands up Postgres 16 the way DX hands it to
a customer: password (SCRAM) login, a `custom` schema, a DB user with read_write scope that may
create tables there, one with read scope, and DX-managed tables with the documented columns. It
also stands up GitHub's side of OIDC: an issuer with an OpenID configuration and a JWKS, and the
token endpoint a GitHub Actions job asks (ACTIONS_ID_TOKEN_REQUEST_URL), signing RS256 tokens
with keys made by `openssl`.

Then it runs the example and attacks it. Each case prints PASS or FAIL; any FAIL exits 1:
identity (a repository writes only under its own id; forged, replayed, relabelled and rolled
back publications are refused by readers), ordering (stale runs, re-run attempts, a renamed
workflow), the contract (migrations, checksums, writer and reader levels, column drift, the v1
views), the README's DX SQL, the organization's portal and its workflow gate, and the errors.

Needs: target/debug/seikika (SEIKIKA_BIN names another build), Postgres 16 binaries (PGBIN,
default /usr/lib/postgresql/16/bin), psql, openssl, bash and jq. Set KEEP=1 to keep the files.
"""

import base64
import concurrent.futures
import hashlib
import http.server
import importlib.util
import json
import os
import re
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
BIN = Path(os.environ.get("SEIKIKA_BIN", ROOT / "target" / "debug" / "seikika"))
PGBIN = Path(os.environ.get("PGBIN", "/usr/lib/postgresql/16/bin"))
FITTING = HERE / "seikika_dx.py"
RUNAS = ["runuser", "-u", "postgres", "--"] if os.geteuid() == 0 else []
PASSWORDS = {"dx_admin": "admin-pw", "dx_rw": "rw-pw", "dx_ro": "ro-pw"}
WORKFLOW = ".github/workflows/seikika.yml"
# Repository ids as GitHub would issue them; the organization's manifest pins the same ones.
REPOS = {"acme/payments": (812345601, 8100001), "acme/platform": (812345602, 8100001),
         "acme/sandbox": (812345699, 8100001), "evil/payments": (912345601, 9100001)}

RESULTS = []


def case(name):
    def wrap(fn):
        started = time.monotonic()
        try:
            detail = fn() or ""
            RESULTS.append(("PASS", name, detail))
        except AssertionError as e:
            RESULTS.append(("FAIL", name, str(e)))
        except Exception as e:  # a crashed case is a failed case
            RESULTS.append(("FAIL", name, f"{type(e).__name__}: {e}"))
        status, _, detail = RESULTS[-1]
        print(f"{status}  {name}: {detail} ({time.monotonic() - started:.1f}s)", flush=True)
        return fn

    return wrap


def free(port):
    with socket.socket() as s:
        return s.connect_ex(("127.0.0.1", port)) != 0


def b64url(data):
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


class DX:
    """Postgres 16 shaped like a DX Data Cloud database."""

    def __init__(self, work):
        self.dir = work / "pg"
        self.port = next(p for p in range(55460, 55520) if free(p))

    def start(self):
        self.dir.mkdir()
        pwfile = self.dir / "pw"
        pwfile.write_text(PASSWORDS["dx_admin"] + "\n")
        if RUNAS:
            shutil.chown(self.dir, "postgres")
            shutil.chown(pwfile, "postgres")
        subprocess.run([*RUNAS, PGBIN / "initdb", "-A", "scram-sha-256", "-U", "dx_admin",
                        "--pwfile", pwfile, "-D", self.dir / "data"],
                       check=True, stdout=subprocess.DEVNULL)
        subprocess.run([*RUNAS, PGBIN / "pg_ctl", "-D", self.dir / "data", "-w", "-o",
                        f"-p {self.port} -k {self.dir} -c listen_addresses=127.0.0.1",
                        "-l", self.dir / "log", "start"], check=True, stdout=subprocess.DEVNULL)
        self.sql("CREATE DATABASE dxdc", db="postgres")
        # DX's side: the custom schema, two DB users and DX-managed tables (documented columns
        # only), which both scopes can read but neither may change.
        self.sql("""
            CREATE SCHEMA custom;
            CREATE ROLE dx_rw LOGIN PASSWORD 'rw-pw';
            CREATE ROLE dx_ro LOGIN PASSWORD 'ro-pw';
            REVOKE CREATE ON SCHEMA public FROM PUBLIC;
            GRANT USAGE, CREATE ON SCHEMA custom TO dx_rw;
            GRANT USAGE ON SCHEMA custom TO dx_ro;
            ALTER DEFAULT PRIVILEGES FOR ROLE dx_rw IN SCHEMA custom GRANT SELECT ON TABLES TO dx_ro;
            CREATE TABLE repos (id BIGINT PRIMARY KEY, source TEXT, organization TEXT, name TEXT,
                                source_table_id BIGINT, external_url TEXT);
            CREATE TABLE github_pulls (id BIGINT PRIMARY KEY, repository_id BIGINT,
                                       created TIMESTAMP, merged TIMESTAMP, open_to_merge INTEGER);
            GRANT SELECT ON repos, github_pulls TO dx_rw, dx_ro;
        """)

    def stop(self):
        subprocess.run([*RUNAS, PGBIN / "pg_ctl", "-D", self.dir / "data", "-w", "-m", "fast",
                        "stop"], check=False, stdout=subprocess.DEVNULL)

    def url(self, user, password=None, port=None):
        password = PASSWORDS[user] if password is None else password
        return f"postgres://{user}:{password}@127.0.0.1:{port or self.port}/dxdc?sslmode=disable"

    def sql(self, script, user="dx_admin", db="dxdc", check=True):
        """Rows as lists of strings; with check=False, (returncode, stderr) instead."""
        env = {**os.environ, "PGPASSWORD": PASSWORDS[user]}
        done = subprocess.run(
            ["psql", "--no-psqlrc", "-h", "127.0.0.1", "-p", str(self.port), "-U", user, "-d", db,
             "-v", "ON_ERROR_STOP=1", "-Atq", "-F", "\t", "-c", script],
            env=env, capture_output=True, text=True, check=False)
        if not check:
            return done.returncode, done.stderr
        assert done.returncode == 0, f"psql as {user}: {done.stderr.strip()}"
        return [line.split("\t") for line in done.stdout.splitlines() if line]

    def as_rw(self, script):
        """DDL a newer seikika_dx.py would run, as the read_write user that owns the tables."""
        return self.sql(script, user="dx_rw")


class Key:
    """An RSA signing key made by openssl, and its JWK."""

    def __init__(self, work, kid, bits=2048):
        self.kid = kid
        self.path = work / f"{kid}.pem"
        subprocess.run(["openssl", "genpkey", "-algorithm", "RSA", "-pkeyopt",
                        f"rsa_keygen_bits:{bits}", "-out", self.path], check=True,
                       capture_output=True)
        modulus = subprocess.run(["openssl", "rsa", "-in", self.path, "-noout", "-modulus"],
                                 check=True, capture_output=True, text=True).stdout
        n = bytes.fromhex(modulus.strip().split("=", 1)[1])
        self.jwk = {"kty": "RSA", "alg": "RS256", "use": "sig", "kid": kid, "n": b64url(n),
                    "e": "AQAB"}

    def sign(self, data):
        return subprocess.run(["openssl", "dgst", "-sha256", "-sign", self.path], input=data,
                              check=True, capture_output=True).stdout


class GitHub:
    """GitHub's OIDC provider and a GitHub Actions job's token endpoint, on loopback."""

    def __init__(self, work):
        self.port = next(p for p in range(18190, 18290) if free(p))
        self.issuer = f"http://127.0.0.1:{self.port}"
        self.keys = [Key(work, "key-1")]
        self.signer = self.keys[0]
        self.jobs = {}  # request token -> the claims of the job that holds it
        github = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_GET(self):
                url = urllib.parse.urlsplit(self.path)
                if url.path == "/.well-known/openid-configuration":
                    body = {"issuer": github.issuer,
                            "jwks_uri": github.issuer + "/.well-known/jwks",
                            "id_token_signing_alg_values_supported": ["RS256"]}
                elif url.path == "/.well-known/jwks":
                    body = {"keys": [k.jwk for k in github.keys]}
                elif url.path == "/idtoken":
                    bearer = self.headers.get("Authorization", "").removeprefix("bearer ")
                    job = github.jobs.get(bearer)
                    if job is None:
                        self.send_error(401)
                        return
                    aud = urllib.parse.parse_qs(url.query)["audience"][0]
                    body = {"value": github.token({**job, "aud": aud})}
                else:
                    self.send_error(404)
                    return
                data = json.dumps(body).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", self.port), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def token(self, claims, key=None, header=None):
        key = key or self.signer
        now = int(time.time())
        claims = {"iss": self.issuer, "iat": now, "nbf": now - 5, "exp": now + 6 * 3600,
                  "jti": secrets.token_hex(8), **claims}
        head = header or {"alg": "RS256", "typ": "JWT", "kid": key.kid}
        signing_input = f"{b64url(json.dumps(head).encode())}.{b64url(json.dumps(claims).encode())}"
        return f"{signing_input}.{b64url(key.sign(signing_input.encode()))}"

    def job(self, repository, run_id, run_number, attempt=1, ref="refs/heads/main",
            event="push", workflow=WORKFLOW, **extra):
        """The environment of a GitHub Actions job with `id-token: write`."""
        repository_id, owner_id = REPOS[repository]
        bearer = secrets.token_hex(16)
        self.jobs[bearer] = {
            "sub": f"repo:{repository}:ref:{ref}", "repository": repository,
            "repository_id": str(repository_id), "repository_owner": repository.split("/")[0],
            "repository_owner_id": str(owner_id), "run_id": str(run_id),
            "run_number": str(run_number), "run_attempt": str(attempt), "ref": ref,
            "ref_type": "branch", "event_name": event, "sha": secrets.token_hex(20),
            "workflow_ref": f"{repository}/{workflow}@{ref}", "workflow_sha": secrets.token_hex(20),
            "repository_visibility": "private", "runner_environment": "github-hosted", **extra}
        return {"ACTIONS_ID_TOKEN_REQUEST_URL": f"{self.issuer}/idtoken?api-version=2.0",
                "ACTIONS_ID_TOKEN_REQUEST_TOKEN": bearer, "GITHUB_ACTIONS": "true",
                "GITHUB_SERVER_URL": "https://github.com", "GITHUB_REPOSITORY": repository}


class Run:
    def __init__(self, dx, github, work):
        self.dx, self.github, self.work = dx, github, work
        self.rw, self.ro = dx.url("dx_rw"), dx.url("dx_ro")

    def fitting(self, url, *args, env=None):
        clean = {k: v for k, v in os.environ.items()
                 if not k.startswith(("PG", "GITHUB_", "ACTIONS_"))}
        clean.update({"DX_DATACLOUD_URL": url, **(env or {})})
        done = subprocess.run([sys.executable, FITTING, *map(str, args)], env=clean,
                              capture_output=True, check=False)
        return done.returncode, done.stdout, done.stderr.decode()

    def publish(self, report, repository, run_id, run_number, *args, **job):
        return self.fitting(self.rw, "publish", report, "--issuer", self.github.issuer,
                            "--workflow", WORKFLOW, *args,
                            env=self.github.job(repository, run_id, run_number, **job))

    def read(self, portal, repository, *args, url=None, pin=True):
        pinned = ["--repository-id", REPOS[repository][0]] if pin else []
        return self.fitting(url or self.ro, "read", "--portal", portal, "--repository",
                            repository, *pinned, "--issuer", self.github.issuer, "--workflow",
                            WORKFLOW, *args)

    def seikika(self, *args, env=None):
        base = {k: v for k, v in os.environ.items() if not k.startswith("PG")}
        base.update(env or {})
        return subprocess.run([BIN, *map(str, args)], env=base, capture_output=True, text=True,
                              check=False)

    def org(self, name, url=None):
        """Build the organization's portal from a copy of the example whose sources trust this
        stand-in issuer instead of GitHub's."""
        example = self.work / "example"
        if not example.exists():
            shutil.copytree(HERE / "org", example / "org")
            shutil.copy(FITTING, example / "seikika_dx.py")
            manifest = example / "org" / "seikika.yaml"
            text = manifest.read_text()
            assert text.count("- read\n") == 2, "the org manifest's sources changed shape"
            manifest.write_text(text.replace(
                "- read\n", f"- read\n        - --issuer\n        - {self.github.issuer}\n"))
        out = self.work / name
        done = self.seikika("report", example / "org", "-o", "web", "--out", out,
                            env={"DX_DATACLOUD_URL": url or self.ro})
        assert done.returncode == 0, done.stderr[-800:]
        report = json.loads((out / "report.json").read_text())
        return out / "report.json", {c["key"]: c for c in report["children"]}

    def count(self, where="TRUE"):
        return int(self.dx.sql(f"SELECT count(*) FROM custom.seikika_publication WHERE {where}")[0][0])


def readme_sql():
    """The SQL blocks of the README, each after a `<!-- dx-sql: NAME -->` marker."""
    text = (HERE / "README.md").read_text()
    blocks = dict(re.findall(r"<!-- dx-sql: ([a-z-]+) -->\s*```sql\n(.*?)```", text, re.S))
    assert blocks, "README.md has no dx-sql blocks"
    return blocks


def scorecard_check(dx, sql, identifier):
    """Run a DX scorecard check as DX does: $entity_identifier becomes the entity's identifier."""
    rows = dx.sql(sql.replace("$entity_identifier", f"'{identifier}'"), user="dx_ro")
    assert len(rows) == 1, f"{identifier}: a check must return one row, got {rows}"
    return tuple(rows[0])


def org_gate(report):
    """The organization workflow's "Every team was read" step, as GitHub runs a `run:` block."""
    lines = (HERE / "workflows" / "org.yml").read_text().splitlines()
    start = next(i for i, line in enumerate(lines) if "name: Every team was read" in line)
    run = next(i for i in range(start, len(lines)) if lines[i].strip() == "run: |")
    indent = len(lines[run]) - len(lines[run].lstrip())
    body = []
    for line in lines[run + 1:]:
        if line.strip() and len(line) - len(line.lstrip()) <= indent:
            break
        body.append(line)
    done = subprocess.run(["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c",
                           "\n".join(body)], env={**os.environ, "REPORT": str(report)},
                          capture_output=True, text=True, check=False)
    return done.returncode, done.stdout


def load_fitting():
    spec = importlib.util.spec_from_file_location("seikika_dx", FITTING)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main():
    for tool in ("psql", "jq", "bash", "openssl"):
        assert shutil.which(tool), f"{tool} is not installed"
    assert BIN.exists(), f"{BIN} is missing: cargo build -p seikika-cli"
    work = Path(tempfile.mkdtemp(prefix="seikika-dx-"))
    if RUNAS:
        os.chmod(work, 0o755)
    dx = DX(work)
    github = GitHub(work)
    try:
        dx.start()
        run(Run(dx, github, work))
    finally:
        github.server.shutdown()
        dx.stop()
        if os.environ.get("KEEP"):
            print(f"kept {work}")
        else:
            shutil.rmtree(work, ignore_errors=True)
    failed = [r for r in RESULTS if r[0] == "FAIL"]
    print(f"\n{len(RESULTS) - len(failed)} passed, {len(failed)} failed")
    return 1 if failed else 0


def run(t):
    dx, github, work = t.dx, t.github, t.work
    team, reports = {}, {}

    # --- Setup and the happy path ---------------------------------------------------------------

    @case("each team portal scores its fixtures into report.json")
    def _():
        for name in ("payments", "platform"):
            done = t.seikika("report", HERE / name, "--fixtures", "-o", "web", "--out", work / name)
            assert done.returncode == 0, f"{name}: {done.stderr[-500:]}"
            reports[name] = work / name / "report.json"
            team[name] = reports[name].read_bytes()
        levels = {n: {e: s["level"] for e, s in json.loads(b)["scores"]["repo-hygiene"].items()}
                  for n, b in team.items()}
        assert levels == {
            "payments": {"repository:acme/ledger": "bronze", "repository:acme/payments-api": "silver"},
            "platform": {"repository:acme/build-images": "none",
                         "repository:acme/platform-infra": "silver"},
        }, levels
        return "payments: silver + bronze; platform: silver + none"

    @case("before the first publish, check and read say there are no tables")
    def _():
        code, _, err = t.fitting(t.ro, "check")
        assert code == 2 and "no Seikika tables" in err, (code, err)
        code, _, err = t.read("payments", "acme/payments")
        assert code == 2 and "no Seikika tables" in err, (code, err)
        code, _, err = t.fitting(t.ro, "migrate")
        assert code == 2 and "permission denied" in err, (code, err)
        return "exit 2; the read user cannot migrate"

    @case("a signed publish creates the contract and keys rows by repository id")
    def _():
        code, out, err = t.publish(reports["payments"], "acme/payments", 7000010, 10)
        assert code == 0, err
        assert out.startswith(b"::add-mask::ey"), "the token was not masked in the job log"
        code, _, err = t.publish(reports["platform"], "acme/platform", 7100007, 7)
        assert code == 0, err
        ledger = dx.sql("SELECT id, min_writer, min_reader FROM custom.seikika_dx_migrations")
        assert ledger == [["1", "1", "1"]], ledger
        rows = dx.sql("SELECT publisher, portal, generation, attempt, repository, run_number,"
                      " workflow, token IS NOT NULL FROM custom.seikika_publication ORDER BY 1")
        assert rows == [
            ["github:812345601", "payments", "7000010", "1", "acme/payments", "10", WORKFLOW, "t"],
            ["github:812345602", "platform", "7100007", "1", "acme/platform", "7", WORKFLOW, "t"],
        ], rows
        counts = dx.sql("SELECT (SELECT count(*) FROM custom.seikika_level),"
                        " (SELECT count(*) FROM custom.seikika_rule_outcome)")
        assert counts == [["4", "16"]], counts
        code, _, err = t.fitting(t.ro, "check")
        assert code == 0 and "contract 1: ok" in err, (code, err)
        return "publisher github:<repository_id>, generation = run id, token stored and masked"

    @case("read verifies GitHub's signature and prints the report byte for byte")
    def _():
        for name in ("payments", "platform"):
            code, out, err = t.read(name, f"acme/{name}", "--max-age", "7d")
            assert code == 0, err
            assert out == team[name], f"{name}: the bytes differ"
            code, out, err = t.read(name, f"acme/{name}", pin=False)
            assert code == 0 and out == team[name], err
        return "with and without a pinned repository id"

    # --- Identity -------------------------------------------------------------------------------

    @case("one repository cannot overwrite another's publication")
    def _():
        before = dx.sql("SELECT report_sha256 FROM custom.seikika_publication"
                        " WHERE publisher = 'github:812345601'")
        # platform's workflow publishes a report under the name `payments`, by mistake or not.
        forged = work / "forged.json"
        forged.write_bytes(team["payments"].replace(b'"silver"', b'"gold"'))
        code, _, err = t.publish(forged, "acme/platform", 7100008, 8)
        assert code == 0, err
        after = dx.sql("SELECT report_sha256 FROM custom.seikika_publication"
                       " WHERE publisher = 'github:812345601'")
        assert before == after, "payments' rows changed"
        code, out, err = t.read("payments", "acme/payments")
        assert code == 0 and out == team["payments"], err
        dx.sql("DELETE FROM custom.seikika_publication WHERE publisher = 'github:812345602'"
               " AND portal = 'payments'")
        return "it lands under platform's id; payments' reader is unaffected"

    @case("only main, a push or schedule, and the pinned workflow may publish")
    def _():
        denied = {
            "a branch": dict(ref="refs/heads/feature"),
            "a pull request": dict(ref="refs/pull/4/merge", event="pull_request"),
            "pull_request_target": dict(event="pull_request_target"),
            "another workflow": dict(workflow=".github/workflows/other.yml"),
        }
        for what, job in denied.items():
            code, _, err = t.publish(reports["payments"], "acme/payments", 7000099, 99, **job)
            assert code == 1 and "token:" in err, (what, code, err)
        assert t.count("generation = 7000099") == 0
        code, _, err = t.fitting(t.rw, "publish", reports["payments"])
        assert code == 2 and "id-token: write" in err, (code, err)
        return "branch, pull_request, pull_request_target and other workflows refused"

    @case("a token GitHub did not sign, or signed for something else, is refused on write")
    def _():
        fitting = load_fitting()
        stranger = Key(work, "key-1-stranger")  # same kid, another key
        weak = Key(work, "weak", bits=1024)
        github.keys.append(weak)
        aud = fitting.audience(fitting.statement("payments", "0" * 64))
        claims = {**github.jobs[next(iter(github.jobs))], "aud": aud}
        tokens = {
            "a stranger's key": github.token(claims, key=stranger, header={
                "alg": "RS256", "typ": "JWT", "kid": "key-1"}),
            "alg none": github.token(claims, header={"alg": "none", "kid": "key-1"}),
            "HS256": github.token(claims, header={"alg": "HS256", "kid": "key-1"}),
            "an unknown kid": github.token(claims, header={"alg": "RS256", "kid": "key-9"}),
            "a 1024-bit key": github.token(claims, key=weak),
            "another audience": github.token({**claims, "aud": "sts.amazonaws.com"}),
            "another issuer": github.token({**claims, "iss": "https://example.com"}),
        }
        fitting._JWKS.clear()
        for what, token in tokens.items():
            try:
                fitting.verify_token(token, github.issuer, aud)
                raise AssertionError(f"{what}: accepted")
            except fitting.Refused:
                pass
        github.keys.remove(weak)
        good = github.token(claims)
        fitting._JWKS.clear()
        assert fitting.verify_token(good, github.issuer, aud)["repository"] == claims["repository"]
        return f"{len(tokens)} forgeries refused; the genuine token verifies"

    @case("readers refuse publications whose rows and token disagree")
    def _():
        columns = ("publisher, portal, generation, attempt, attested_at, writer, issuer, repository,"
                   " repository_id, owner_id, workflow, run_number, ref, event, commit_sha, run_url,"
                   " token, statement, report_sha256, report")
        copy = f"INSERT INTO custom.seikika_publication ({columns}) SELECT "
        attacks = {
            # payments' genuine row, replayed as platform's publication of `payments`
            "replayed into another repository": (
                copy + columns.replace("publisher,", "'github:812345602',", 1)
                .replace("repository,", "'acme/platform',", 1)
                .replace("repository_id,", "812345602,", 1),
                "payments", "acme/platform"),
            # payments' row relabelled as a newer generation (a rollback that looks fresh)
            "relabelled as newer": (
                copy + columns.replace("generation,", "generation + 1,", 1)
                .replace("attested_at,", "NOW() + INTERVAL '1 minute',", 1),
                "payments", "acme/payments"),
        }
        for what, (insert, portal, repository) in attacks.items():
            dx.as_rw(insert + " FROM custom.seikika_publication"
                     " WHERE publisher = 'github:812345601' AND generation = 7000010")
            code, _, err = t.read(portal, repository)
            assert code == 1, (what, code, err)
            dx.as_rw("DELETE FROM custom.seikika_publication WHERE published_at > NOW() - INTERVAL"
                     " '5 seconds' AND NOT (publisher = 'github:812345601' AND generation = 7000010)"
                     " AND NOT (publisher = 'github:812345602' AND generation = 7100007)")
        code, out, err = t.read("payments", "acme/payments")
        assert code == 0 and out == team["payments"], err
        return ", ".join(attacks) + ": exit 1"

    @case("a repository recreated under the same name is not trusted by name alone")
    def _():
        # acme/payments deleted and recreated by someone else: same name, another id.
        evil = dict(REPOS)
        evil_id = REPOS["evil/payments"][0]
        REPOS["acme/payments"] = (evil_id, 9100001)
        try:
            code, _, err = t.publish(reports["payments"], "acme/payments", 9000001, 1)
            assert code == 0, err
        finally:
            REPOS.update(evil)
        code, _, err = t.read("payments", "acme/payments", pin=False)
        assert code == 1 and "more than one repository" in err, (code, err)
        code, out, err = t.read("payments", "acme/payments")
        assert code == 0 and out == team["payments"], err
        dx.as_rw(f"DELETE FROM custom.seikika_publication WHERE publisher = 'github:{evil_id}'")
        return "by name: refused as ambiguous; pinned id: the original repository"

    @case("age comes from GitHub's signed iat, not from a database column")
    def _():
        fitting = load_fitting()
        old = int(time.time()) - 8 * 86400
        text = fitting.statement("payments", hashlib.sha256(team["payments"]).hexdigest())
        job = github.jobs[github.job("acme/payments", 7000001, 1)["ACTIONS_ID_TOKEN_REQUEST_TOKEN"]]
        token = github.token({**job, "aud": fitting.audience(text), "iat": old, "nbf": old,
                              "exp": old + 3600})
        dx.as_rw(
            "DELETE FROM custom.seikika_publication WHERE publisher = 'github:812345601';"
            "INSERT INTO custom.seikika_publication (publisher, portal, generation, attempt,"
            " attested_at, published_at, writer, issuer, repository, repository_id, owner_id,"
            " workflow, run_number, ref, event, token, statement, report_sha256, report) VALUES"
            f" ('github:812345601', 'payments', 7000001, 1, to_timestamp({old}), NOW(), 1,"
            f" '{github.issuer}', 'acme/payments', 812345601, 8100001, '{WORKFLOW}', 1,"
            f" 'refs/heads/main', 'push', '{token}', $s${text}$s$,"
            f" '{hashlib.sha256(team['payments']).hexdigest()}',"
            f" decode('{team['payments'].hex()}', 'hex'))")
        code, _, err = t.read("payments", "acme/payments", "--max-age", "7d")
        assert code == 1 and "older than 7d" in err, (code, err)
        dx.as_rw("UPDATE custom.seikika_publication SET attested_at = NOW()"
                 " WHERE publisher = 'github:812345601'")
        code, _, err = t.read("payments", "acme/payments", "--max-age", "7d")
        assert code == 1 and "do not match its token" in err, (code, err)
        code, _, err = t.publish(reports["payments"], "acme/payments", 7000010, 10)
        assert code == 0, err
        code, out, _ = t.read("payments", "acme/payments", "--max-age", "7d")
        assert out == team["payments"]
        return "an 8-day-old token is stale even with published_at = now; a moved date is caught"

    @case("after GitHub rotates its key, old tokens are refused and a new publish recovers")
    def _():
        github.keys.append(Key(work, "key-2"))
        github.signer = github.keys[-1]
        github.keys.pop(0)
        code, _, err = t.read("platform", "acme/platform")
        assert code == 1 and "rotated" in err, (code, err)
        code, _, err = t.publish(reports["platform"], "acme/platform", 7100009, 9)
        assert code == 0, err
        code, out, err = t.read("platform", "acme/platform")
        assert code == 0 and out == team["platform"], err
        code, _, err = t.publish(reports["payments"], "acme/payments", 7000012, 12)
        assert code == 0, err
        return "kid key-1 gone from the JWKS: exit 1 until each team publishes with key-2"

    # --- Ordering -------------------------------------------------------------------------------

    @case("a run that finishes after a newer run is not published")
    def _():
        late = work / "late.json"
        late.write_bytes(team["payments"] + b"\n")
        code, _, err = t.publish(late, "acme/payments", 7000005, 5)
        assert code == 0 and "not published" in err, (code, err)
        code, out, _ = t.read("payments", "acme/payments")
        assert out == team["payments"], "the late run replaced the newer one"
        return err.strip()

    @case("a re-run replaces its earlier attempt; a late earlier attempt does not")
    def _():
        rerun = work / "rerun.json"
        rerun.write_bytes(team["payments"] + b" ")
        code, _, err = t.publish(rerun, "acme/payments", 7000012, 12, attempt=2)
        assert code == 0, err
        rows = dx.sql("SELECT attempt FROM custom.seikika_publication"
                      " WHERE publisher = 'github:812345601' AND generation = 7000012")
        assert rows == [["2"]], rows
        code, out, _ = t.read("payments", "acme/payments")
        assert out == rerun.read_bytes()
        code, _, err = t.publish(reports["payments"], "acme/payments", 7000012, 12, attempt=1)
        assert code == 0 and "not published" in err, (code, err)
        code, _, err = t.publish(reports["payments"], "acme/payments", 7000012, 12, attempt=2)
        assert code == 1 and "different report" in err, (code, err)
        code, _, err = t.publish(rerun, "acme/payments", 7000012, 12, attempt=2)
        assert code == 0 and "already published" in err, (code, err)
        code, _, err = t.publish(reports["payments"], "acme/payments", 7000013, 13)
        assert code == 0, err
        return "attempt 2 replaced 1; attempt 1 late: skipped; same attempt, other bytes: exit 1"

    @case("a renamed workflow starts its run numbers again and still publishes")
    def _():
        code, _, err = t.fitting(
            t.rw, "publish", reports["platform"], "--issuer", github.issuer,
            env=github.job("acme/platform", 7100100, 1, workflow=".github/workflows/portal.yml"))
        assert code == 0, err
        code, out, err = t.fitting(t.ro, "read", "--portal", "platform", "--repository",
                                   "acme/platform", "--issuer", github.issuer)
        assert code == 0 and out == team["platform"], err
        newest = dx.sql("SELECT workflow, run_number FROM custom.seikika_v1_publications"
                        " WHERE portal = 'platform' AND current")
        assert newest == [[".github/workflows/portal.yml", "1"]], newest
        code, _, err = t.read("platform", "acme/platform")
        assert code == 1 and "workflow" in err, "the pinned workflow accepted another file"
        code, _, err = t.publish(reports["platform"], "acme/platform", 7100101, 10)
        assert code == 0, err
        return "run 1 of portal.yml is current (ordered by write sequence); a --workflow pin refuses it"

    @case("concurrent publishes from both teams neither deadlock nor lose the newest")
    def _():
        jobs = [("payments", "acme/payments", 7000020 + i, 20 + i) for i in range(4)]
        jobs += [("platform", "acme/platform", 7100020 + i, 20 + i) for i in range(4)]
        with concurrent.futures.ThreadPoolExecutor(8) as pool:
            results = list(pool.map(lambda j: t.publish(reports[j[0]], *j[1:]), jobs))
        assert all(code == 0 for code, _, _ in results), [r[2] for r in results if r[0]]
        current = dx.sql("SELECT portal, run_number FROM custom.seikika_v1_publications"
                         " WHERE current ORDER BY portal")
        skipped = sum("not published" in err for _, _, err in results)
        assert current == [["payments", "23"], ["platform", "23"]], (current, skipped)
        stored = dx.sql("SELECT portal, max(run_number) FROM custom.seikika_publication"
                        " GROUP BY portal ORDER BY portal")
        assert stored == [["payments", "23"], ["platform", "23"]], stored
        return f"8 publishes, {skipped} skipped as stale, run 23 newest for each team"

    # --- The contract ---------------------------------------------------------------------------

    @case("a newer, additive migration leaves this script working")
    def _():
        dx.as_rw("""
            ALTER TABLE custom.seikika_level ADD COLUMN note TEXT;
            CREATE OR REPLACE VIEW custom.seikika_v1_levels AS
            SELECT p.publisher, p.portal, p.generation, p.attested_at, p.repository, p.signed,
                   p.current, l.scorecard, l.entity, l.entity_kind, l.entity_key, l.level,
                   l.level_rank, s.level_count, l.note
            FROM custom.seikika_v1_publications p
            JOIN custom.seikika_scorecard s ON s.publisher = p.publisher AND s.portal = p.portal
             AND s.generation = p.generation
            JOIN custom.seikika_level l ON l.publisher = s.publisher AND l.portal = s.portal
             AND l.generation = s.generation AND l.scorecard = s.scorecard;
            INSERT INTO custom.seikika_dx_migrations
              (id, description, sha256, min_writer, min_reader, applied_by)
            VALUES (2, 'a note on each level', repeat('2', 64), 1, 1, 'a newer seikika_dx.py');
        """)
        code, _, err = t.publish(reports["payments"], "acme/payments", 7000030, 30)
        assert code == 0, err
        code, out, err = t.read("payments", "acme/payments")
        assert code == 0 and out == team["payments"], err
        code, _, err = t.fitting(t.ro, "check")
        assert code == 0 and "newer columns: note" in err and "[2]" in err, (code, err)
        return "publish and read work; check notes the new column and migration 2"

    @case("Postgres refuses to change a v1 view's existing columns")
    def _():
        code, err = dx.sql("CREATE OR REPLACE VIEW custom.seikika_v1_levels AS SELECT"
                           " publisher, portal FROM custom.seikika_level", user="dx_rw",
                           check=False)
        assert code != 0 and "cannot drop columns from view" in err, (code, err)
        return err.strip().splitlines()[0][:80]

    @case("a migration older writers would get wrong stops them, and readers when it must")
    def _():
        dx.as_rw("INSERT INTO custom.seikika_dx_migrations (id, description, sha256, min_writer,"
                 " min_reader, applied_by) VALUES (3, 'breaking for writers', repeat('3', 64),"
                 " 3, 1, 'a newer seikika_dx.py')")
        code, _, err = t.publish(reports["payments"], "acme/payments", 7000031, 31)
        assert code == 2 and "newer seikika_dx.py to act as a writer" in err, (code, err)
        code, out, _ = t.read("payments", "acme/payments")
        assert code == 0 and out == team["payments"], "a reader was stopped by a writer change"
        dx.as_rw("UPDATE custom.seikika_dx_migrations SET min_reader = 3 WHERE id = 3")
        code, _, err = t.read("payments", "acme/payments")
        assert code == 2 and "as a reader" in err, (code, err)
        dx.as_rw("DELETE FROM custom.seikika_dx_migrations WHERE id = 3")
        return "min_writer 3: publish exit 2, read fine; min_reader 3: read exit 2"

    @case("an edited migration or a changed column is detected")
    def _():
        dx.as_rw("UPDATE custom.seikika_dx_migrations SET sha256 = repeat('0', 64) WHERE id = 1")
        code, _, err = t.read("payments", "acme/payments")
        assert code == 2 and "migration 1 in the database differs" in err, (code, err)
        code, _, err = t.publish(reports["payments"], "acme/payments", 7000032, 32)
        assert code == 2 and "migration 1 in the database differs" in err, (code, err)
        fitting = load_fitting()
        dx.as_rw(f"UPDATE custom.seikika_dx_migrations SET sha256 = "
                 f"'{fitting.checksum(fitting.MIGRATIONS[0])}' WHERE id = 1")
        dx.as_rw("ALTER TABLE custom.seikika_publication ALTER COLUMN event TYPE varchar(40)")
        code, _, err = t.fitting(t.ro, "check")
        assert code == 2 and "seikika_publication: columns differ" in err, (code, err)
        dx.as_rw("ALTER TABLE custom.seikika_publication ALTER COLUMN event TYPE text")
        code, _, err = t.fitting(t.ro, "check")
        assert code == 0, err
        return "checksum: read and publish exit 2; a column retyped by hand: check exit 2"

    @case("removing a publication removes its rows, and --keep prunes old generations")
    def _():
        for i in range(3):
            code, _, err = t.publish(reports["platform"], "acme/platform", 7100040 + i, 40 + i,
                                     "--keep", 2)
            assert code == 0, err
        kept = dx.sql("SELECT run_number FROM custom.seikika_publication"
                      " WHERE publisher = 'github:812345602' ORDER BY 1")
        assert kept == [["41"], ["42"]], kept
        orphans = dx.sql("SELECT count(*) FROM custom.seikika_level l WHERE NOT EXISTS (SELECT 1"
                         " FROM custom.seikika_publication p WHERE (p.publisher, p.portal,"
                         " p.generation) = (l.publisher, l.portal, l.generation))")
        assert orphans == [["0"]], orphans
        return "platform keeps runs 41 and 42; no orphaned levels"

    # --- Unsigned publications ------------------------------------------------------------------

    @case("an unsigned publication is kept apart and ignored by signed readers")
    def _():
        code, _, err = t.fitting(t.rw, "publish", reports["payments"], "--unsigned",
                                 "--generation", 1)
        assert code == 0, err
        code, out, err = t.fitting(t.ro, "read", "--portal", "payments", "--unsigned")
        assert code == 0 and out == team["payments"], err
        code, out, _ = t.read("payments", "acme/payments")
        assert code == 0 and out == team["payments"]
        code, _, err = t.fitting(t.rw, "publish", reports["payments"], "--unsigned")
        assert code == 2, err
        return "read --unsigned returns it; --repository readers never see it"

    # --- DX's side ------------------------------------------------------------------------------

    sql = readme_sql()

    @case("README: the level check gives PASS, WARN and FAIL as DX expects")
    def _():
        got = {i: scorecard_check(dx, sql["level-check"], i) for i in
               ("payments-api", "ledger", "platform-infra", "build-images", "billing")}
        assert got == {
            "payments-api": ("PASS", "silver"), "ledger": ("WARN", "bronze"),
            "platform-infra": ("PASS", "silver"), "build-images": ("FAIL", "none"),
            "billing": ("FAIL", "not scored by Seikika"),
        }, got
        dx.as_rw("UPDATE custom.seikika_publication SET attested_at = attested_at - INTERVAL"
                 " '9 days' WHERE publisher = 'github:812345602'")
        status, output = scorecard_check(dx, sql["level-check"], "platform-infra")
        dx.as_rw("UPDATE custom.seikika_publication SET attested_at = attested_at + INTERVAL"
                 " '9 days' WHERE publisher = 'github:812345602'")
        assert status == "WARN" and output.startswith("silver (stale"), (status, output)
        return "silver PASS, bronze WARN, none and unscored FAIL, 9 days old WARN (stale)"

    @case("README: the rule check reports the failing rule's evidence")
    def _():
        got = {i: scorecard_check(dx, sql["rule-check"], i) for i in
               ("payments-api", "ledger", "billing")}
        assert got == {
            "payments-api": ("PASS", "pass"),
            "ledger": ("FAIL", "no readable LICENSE at the root"),
            "billing": ("FAIL", "not scored by Seikika"),
        }, got
        return "ledger FAIL: no readable LICENSE at the root"

    @case("README: Data Studio joins the levels with DX's pull requests")
    def _():
        dx.sql("""
            INSERT INTO repos VALUES
              (1, 'github', 'acme', 'payments-api', 101, 'https://github.com/acme/payments-api'),
              (2, 'github', 'acme', 'ledger', 102, 'https://github.com/acme/ledger'),
              (3, 'github', 'acme', 'platform-infra', 103, 'https://github.com/acme/platform-infra'),
              (4, 'github', 'acme', 'build-images', 104, 'https://github.com/acme/build-images'),
              (5, 'gitlab', 'acme', 'ledger', 205, 'https://gitlab.example/acme/ledger');
            INSERT INTO github_pulls VALUES
              (1, 101, NOW() - INTERVAL '3 days', NOW() - INTERVAL '2 days', 7200),
              (2, 101, NOW() - INTERVAL '3 days', NOW() - INTERVAL '2 days', 14400),
              (3, 101, NOW() - INTERVAL '3 days', NOW() - INTERVAL '2 days', 21600),
              (4, 103, NOW() - INTERVAL '3 days', NOW() - INTERVAL '2 days', 28800),
              (5, 102, NOW() - INTERVAL '3 days', NOW() - INTERVAL '2 days', 36000),
              (6, 104, NOW() - INTERVAL '5 days', NOW() - INTERVAL '1 day', 108000),
              (7, 104, NOW() - INTERVAL '5 days', NOW() - INTERVAL '1 day', 180000),
              (8, 104, NOW() - INTERVAL '99 days', NOW() - INTERVAL '90 days', 999999),
              (9, 205, NOW() - INTERVAL '3 days', NOW() - INTERVAL '2 days', 3600);
        """)
        got = dx.sql(sql["merge-time"], user="dx_ro")
        expected = [["silver", "2", "4", "5.0"], ["bronze", "1", "1", "10.0"],
                    ["none", "1", "2", "40.0"]]
        assert got == expected, got
        return "silver 5.0 h, bronze 10.0 h, none 40.0 h median to merge"

    @case("README: the daily trend counts each portal's last signed generation of the day")
    def _():
        got = dx.sql(sql["trend"], user="dx_ro")
        today = dx.sql("SELECT CURRENT_DATE")[0][0]
        assert got == [[today, "silver", "2"], [today, "bronze", "1"], [today, "none", "1"]], got
        return f"{today}: 2 silver, 1 bronze, 1 none"

    @case("audit verifies the current publications and finds rows changed behind them")
    def _():
        dx.as_rw("DELETE FROM custom.seikika_publication WHERE publisher = 'unsigned'")
        code, _, err = t.fitting(t.ro, "audit", "--issuer", github.issuer, "--max-age", "7d")
        assert code == 0, err
        dx.as_rw("UPDATE custom.seikika_level SET level = 'silver', level_rank = 2"
                 " WHERE entity_key = 'acme/ledger'")
        code, out, err = t.fitting(t.ro, "audit", "--issuer", github.issuer,
                                   env={"GITHUB_ACTIONS": "true"})
        assert code == 1 and "seikika_level does not match the signed report" in err, (code, err)
        assert b"::warning title=DX publication::acme/payments payments" in out, out
        status, _ = scorecard_check(dx, sql["level-check"], "ledger")
        assert status == "PASS", "the stand-in did not apply the change"
        code, _, _ = t.publish(reports["payments"], "acme/payments", 7000033, 33)
        assert code == 0
        code, _, err = t.fitting(t.ro, "audit", "--issuer", github.issuer)
        assert code == 0, err
        return "clean: exit 0; a level edited in place: exit 1 with a warning; republish heals"

    # --- The organization's portal --------------------------------------------------------------

    @case("the organization's portal reads both teams from DX, verified")
    def _():
        report, children = t.org("org")
        assert sorted(children) == ["payments", "platform"], sorted(children)
        for name, child in children.items():
            assert child["source"]["status"] == "fresh", (name, child["source"])
            assert child["source"]["transport"] == "command", child["source"]
            assert child["digest"] == hashlib.sha256(team[name]).hexdigest(), name
        code, out = org_gate(report)
        assert code == 0 and "::warning" not in out, (code, out)
        return "2 children fresh, digests equal the teams' report.json; the gate passes"

    @case("a tampered publication makes that team unavailable; the rest still deploy")
    def _():
        dx.as_rw("UPDATE custom.seikika_publication SET report = report || '\\x20'::bytea"
                 " WHERE publisher = 'github:812345601' AND generation = 7000033")
        report, children = t.org("org-tampered")
        assert children["payments"]["source"]["status"] == "unavailable", children["payments"]
        assert "SHA-256" in children["payments"]["source"].get("error", ""), children["payments"]
        assert children["platform"]["source"]["status"] == "fresh", children["platform"]
        code, out = org_gate(report)
        assert code == 0 and "::warning title=payments not read::" in out, (code, out)
        return "payments unavailable with a warning, platform fresh"

    @case("when no team can be read, the organization workflow stops before deploying")
    def _():
        dx.as_rw("DELETE FROM custom.seikika_publication WHERE publisher = 'github:812345602'")
        report, _ = t.org("org-none")
        code, out = org_gate(report)
        assert code == 1 and "::error::" in out and out.count("::warning") == 2, (code, out)
        return "two warnings, then exit 1"

    # --- Errors ---------------------------------------------------------------------------------

    @case("a wrong password fails without naming the host, user or password")
    def _():
        bad = dx.url("dx_ro", password="not-the-password")
        code, _, err = t.read("payments", "acme/payments", url=bad)
        assert code == 2 and "<user>" in err and "<host>" in err, (code, err)
        for secret in ("dx_ro", "127.0.0.1", "not-the-password"):
            assert secret not in err, f"{secret!r} in {err!r}"
        report, _ = t.org("org-denied", url=bad)
        text = report.read_text()
        assert "dx_ro" not in text and "not-the-password" not in text, "the org report leaks"
        return err.strip()[:100]

    @case("the read user cannot publish; bad input is refused before the database")
    def _():
        code, _, err = t.fitting(t.ro, "publish", reports["payments"], "--unsigned",
                                 "--generation", 5)
        assert code == 2 and "permission denied" in err, (code, err)
        big = work / "big.json"
        big.write_bytes(b'{"scores": {}, "pad": "' + b"x" * (16 * 1024 * 1024) + b'"}')
        junk = work / "junk.json"
        junk.write_text('{"portal": "x"}')
        refusals = {
            "over 16 MiB": ([big, "--portal", "payments"], "16777216 bytes"),
            "not a report": ([junk, "--portal", "payments"], "not a Seikika report"),
            "another portal's report": ([reports["payments"], "--portal", "platform"],
                                        "is portal 'payments'"),
            "--generation on a signed publish": ([reports["payments"], "--generation", 3],
                                                 "only for --unsigned"),
        }
        for what, (args, message) in refusals.items():
            code, _, err = t.fitting(t.rw, "publish", *args)
            assert code == 2 and message in err, (what, code, err)
        closed = next(p for p in range(55520, 55600) if free(p))
        code, _, _ = t.read("payments", "acme/payments", url=dx.url("dx_ro", port=closed))
        assert code == 2
        code, _, err = t.read("billing", "acme/payments")
        assert code == 1 and "no publication" in err, (code, err)
        return "exit 2 for each; a closed port exit 2; an unknown portal exit 1"


if __name__ == "__main__":
    sys.exit(main())
