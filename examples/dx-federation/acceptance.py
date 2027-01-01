#!/usr/bin/env python3
"""The DX federation example, run for real against stand-ins for DX Data Cloud and GitHub.

DX custom tables are Postgres tables in the `custom` schema of a DX Data Cloud database
(https://docs.getdx.com/custom-tables/). This script stands up Postgres 16 the way DX hands it to
a customer: password (SCRAM) login, a `custom` schema, a DB user with read_write scope that may
create tables there, one with read scope, and DX-managed tables with the documented columns. It
also stands up GitHub's side of OIDC: an issuer with an OpenID configuration and a JWKS, and the
token endpoint a GitHub Actions job asks (ACTIONS_ID_TOKEN_REQUEST_URL), signing RS256 tokens
with keys made by `openssl`.

Team reports are built by the real `seikika report`, which stamps `publication.publisher` from
GitHub's environment or a verified OIDC token. Then the script runs the example and attacks it.
Each case prints PASS or FAIL; any FAIL exits 1: identity (publishers, the organization's pins,
relabelled rows), ordering (stale runs, re-run attempts, concurrent publishes), the schema
contract (migrations, levels, ledger and column drift), the README's DX SQL, the organization's
portal and its workflow gate, and the errors.

Needs: target/debug/seikika (SEIKIKA_BIN names another build), Postgres 16 binaries (PGBIN,
default /usr/lib/postgresql/16/bin), psql, openssl, git, bash and jq. Set KEEP=1 to keep the files.
"""

import base64
import concurrent.futures
import hashlib
import http.client
import http.server
import json
import os
import re
import secrets
import shutil
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
BIN = Path(
    os.environ.get("SEIKIKA_BIN", ROOT / "target" / "debug" / "seikika")
).resolve()
PGBIN = Path(os.environ.get("PGBIN", "/usr/lib/postgresql/16/bin"))
RUNAS = ["runuser", "-u", "postgres", "--"] if os.geteuid() == 0 else []
PASSWORDS = {"dx_admin": "admin-pw", "dx_rw": "rw-pw", "dx_ro": "ro-pw"}
WORKFLOW = ".github/workflows/seikika.yml"
# seikika-dx, built beside seikika, and the contract built into it.
DXBIN = Path(os.environ.get("SEIKIKA_DX_BIN", BIN.parent / "seikika-dx")).resolve()
CONTRACT = ROOT / "crates" / "seikika-dx" / "contract" / "schema-contract.yaml"
# Repository ids as GitHub would issue them; the organization's manifest pins acme's.
REPOS = {
    "acme/payments": 812345601,
    "acme/platform": 812345602,
    "evil/payments": 912345601,
    "acme/org": 812345700,
}
ACME, PLATFORM, EVIL, ORG = (f"github:github.com/{i}" for i in REPOS.values())
PROCESSES = []  # started in the background, stopped at the end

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
        print(
            f"{status}  {name}: {detail} ({time.monotonic() - started:.1f}s)",
            flush=True,
        )
        return fn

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


def b64url(data):
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def sha256(data):
    return hashlib.sha256(data).hexdigest()


class DX:
    """Postgres 16 shaped like a DX Data Cloud database."""

    def __init__(self, work):
        self.dir = work / "pg"
        # Below the ports Linux gives to outgoing connections.
        self.port = next(p for p in range(25460, 25520) if free(p))

    def start(self):
        self.dir.mkdir()
        if RUNAS:
            shutil.chown(self.dir, "postgres")
        # No password file: the Unix socket in this run's own directory is trusted for setup,
        # and every connection the tests make is TCP, which needs the password.
        subprocess.run(
            [
                *RUNAS,
                PGBIN / "initdb",
                "--auth-local=trust",
                "--auth-host=scram-sha-256",
                "-U",
                "dx_admin",
                "-D",
                self.dir / "data",
            ],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        subprocess.run(
            [
                *RUNAS,
                PGBIN / "pg_ctl",
                "-D",
                self.dir / "data",
                "-w",
                "-o",
                f"-p {self.port} -k {self.dir} -c listen_addresses=127.0.0.1",
                "-l",
                self.dir / "log",
                "start",
            ],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        subprocess.run(
            ["psql", "--no-psqlrc", "-h", self.dir, "-p", str(self.port), "-U", "dx_admin",
             "-d", "postgres", "-v", "ON_ERROR_STOP=1", "-q",
             "-c", f"ALTER ROLE dx_admin PASSWORD '{PASSWORDS['dx_admin']}'"],
            check=True,
            stdout=subprocess.DEVNULL,
        )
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
        subprocess.run(
            [
                *RUNAS,
                PGBIN / "pg_ctl",
                "-D",
                self.dir / "data",
                "-w",
                "-m",
                "fast",
                "stop",
            ],
            check=False,
            stdout=subprocess.DEVNULL,
        )

    def url(self, user, password=None, port=None):
        password = PASSWORDS[user] if password is None else password
        return f"postgres://{user}:{password}@127.0.0.1:{port or self.port}/dxdc?sslmode=disable"

    def sql(self, script, user="dx_admin", db="dxdc", check=True):
        """Rows as lists of strings; with check=False, (returncode, stderr) instead."""
        env = {**os.environ, "PGPASSWORD": PASSWORDS[user]}
        done = subprocess.run(
            [
                "psql",
                "--no-psqlrc",
                "-h",
                "127.0.0.1",
                "-p",
                str(self.port),
                "-U",
                user,
                "-d",
                db,
                "-v",
                "ON_ERROR_STOP=1",
                "-Atq",
                "-F",
                "\t",
                "-c",
                script,
            ],
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
        if not check:
            return done.returncode, done.stderr
        assert done.returncode == 0, f"psql as {user}: {done.stderr.strip()}"
        return [line.split("\t") for line in done.stdout.splitlines() if line]

    def as_rw(self, script):
        """What anyone holding the read_write connection string can do."""
        return self.sql(script, user="dx_rw")


class Key:
    """An RSA signing key made by openssl, and its JWK."""

    def __init__(self, work, kid):
        self.kid = kid
        self.path = work / f"{kid}-{secrets.token_hex(4)}.pem"
        subprocess.run(
            [
                "openssl",
                "genpkey",
                "-algorithm",
                "RSA",
                "-pkeyopt",
                "rsa_keygen_bits:2048",
                "-out",
                self.path,
            ],
            check=True,
            capture_output=True,
        )
        modulus = subprocess.run(
            ["openssl", "rsa", "-in", self.path, "-noout", "-modulus"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout
        n = bytes.fromhex(modulus.strip().split("=", 1)[1])
        self.jwk = {
            "kty": "RSA",
            "alg": "RS256",
            "use": "sig",
            "kid": kid,
            "n": b64url(n),
            "e": "AQAB",
        }

    def sign(self, data):
        return subprocess.run(
            ["openssl", "dgst", "-sha256", "-sign", self.path],
            input=data,
            check=True,
            capture_output=True,
        ).stdout


def tls(directory):
    """A CA and a certificate for 127.0.0.1 that it signs, made by openssl; returns the CA."""
    directory.mkdir()
    (directory / "ext").write_text(
        "subjectAltName=IP:127.0.0.1\nbasicConstraints=CA:FALSE\n"
        "extendedKeyUsage=serverAuth\n"
    )
    for argv in (
        [
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            "ca.key",
            "-out",
            "ca.pem",
            "-days",
            "1",
            "-subj",
            "/CN=stand-in GitHub CA",
            "-addext",
            "basicConstraints=critical,CA:TRUE",
            "-addext",
            "keyUsage=critical,keyCertSign",
        ],
        [
            "req",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            "leaf.key",
            "-out",
            "leaf.csr",
            "-subj",
            "/CN=127.0.0.1",
        ],
        [
            "x509",
            "-req",
            "-in",
            "leaf.csr",
            "-CA",
            "ca.pem",
            "-CAkey",
            "ca.key",
            "-CAcreateserial",
            "-out",
            "leaf.pem",
            "-days",
            "1",
            "-extfile",
            "ext",
        ],
    ):
        subprocess.run(
            ["openssl", *argv], cwd=directory, check=True, capture_output=True
        )
    return directory / "ca.pem"


class GitHub:
    """GitHub's OIDC provider and a GitHub Actions job's token endpoint, on loopback. Mirrors the
    stand-in issuer in crates/seikika-identity/src/tests.rs."""

    def __init__(self, work):
        self.port = next(p for p in range(18190, 18290) if free(p))
        # The manifest takes an https issuer only, so the stand-in serves TLS with a certificate
        # from its own CA, which the builds trust through SSL_CERT_FILE.
        self.issuer = f"https://127.0.0.1:{self.port}"
        self.ca = tls(work / "tls")
        self.key = Key(work, "key-1")
        self.signer = self.key  # what the token endpoint signs with; a test may swap it
        self.jobs = {}  # request token -> the claims of the job that holds it
        self.issued = []  # every token handed out, to check none is stored
        github = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_GET(self):
                url = urllib.parse.urlsplit(self.path)
                if url.path == "/.well-known/openid-configuration":
                    body = {
                        "issuer": github.issuer,
                        "jwks_uri": github.issuer + "/keys",
                    }
                elif url.path == "/keys":
                    body = {"keys": [github.key.jwk]}
                elif url.path == "/idtoken":
                    auth = self.headers.get("Authorization", "")
                    job = github.jobs.get(auth.partition(" ")[2])
                    if not auth.lower().startswith("bearer ") or job is None:
                        self.send_error(401)
                        return
                    aud = urllib.parse.parse_qs(url.query)["audience"][0]
                    body = {"value": github.token({"aud": aud, **job})}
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
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.minimum_version = ssl.TLSVersion.TLSv1_2
        context.load_cert_chain(work / "tls" / "leaf.pem", work / "tls" / "leaf.key")
        self.server.socket = context.wrap_socket(self.server.socket, server_side=True)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def token(self, claims):
        now = int(time.time())
        claims = {
            "iss": self.issuer,
            "iat": now,
            "nbf": now - 5,
            "exp": now + 300,
            **claims,
        }
        head = {"alg": "RS256", "typ": "JWT", "kid": self.signer.kid}
        signing_input = (
            f"{b64url(json.dumps(head).encode())}.{b64url(json.dumps(claims).encode())}"
        )
        token = f"{signing_input}.{b64url(self.signer.sign(signing_input.encode()))}"
        self.issued.append(token)
        return token

    def job(self, env, **extra):
        """A GitHub Actions job with `id-token: write`: ENV (see `actions`) plus a request token
        whose OIDC token carries the same claims."""
        bearer = secrets.token_hex(16)
        repository, ref = env["GITHUB_REPOSITORY"], env["GITHUB_REF"]
        self.jobs[bearer] = {
            "sub": f"repo:{repository}:ref:{ref}",
            "repository": repository,
            "repository_id": env["GITHUB_REPOSITORY_ID"],
            "ref": ref,
            "ref_type": "branch",
            "event_name": env["GITHUB_EVENT_NAME"],
            "workflow_ref": env["GITHUB_WORKFLOW_REF"],
            "run_id": env["GITHUB_RUN_ID"],
            "run_number": env["GITHUB_RUN_NUMBER"],
            "run_attempt": env["GITHUB_RUN_ATTEMPT"],
            "sha": env["GITHUB_SHA"],
            **extra,
        }
        return {
            **env,
            "ACTIONS_ID_TOKEN_REQUEST_URL": f"{self.issuer}/idtoken?api-version=2.0",
            "ACTIONS_ID_TOKEN_REQUEST_TOKEN": bearer,
            "SSL_CERT_FILE": str(self.ca),
            "NO_PROXY": "127.0.0.1",
            "no_proxy": "127.0.0.1",
        }


class Proxy:
    """`seikika-dx serve`: the only holder of the read_write credential, on loopback."""

    def __init__(self, work, github, url, policy, name="proxy"):
        self.port = next(p for p in range(18390, 18490) if free(p))
        self.url = f"http://127.0.0.1:{self.port}"
        self.policy = work / f"{name}-policy.yaml"
        self.policy.write_text(policy.replace("ISSUER", github.issuer))
        self.log = work / f"{name}.log"
        self.process = subprocess.Popen(
            [DXBIN, "serve", "--policy", self.policy, "--listen", f"127.0.0.1:{self.port}"],
            env=clean_env(
                {
                    "DX_DATACLOUD_URL": url,
                    "SSL_CERT_FILE": str(github.ca),
                    "NO_PROXY": "127.0.0.1",
                    "no_proxy": "127.0.0.1",
                }
            ),
            stdout=subprocess.DEVNULL,
            stderr=self.log.open("wb"),
        )
        PROCESSES.append(self.process)
        for _ in range(200):
            if self.get("/healthz")[0] == 200:
                return
            assert self.process.poll() is None, self.log.read_text()
            time.sleep(0.05)
        raise AssertionError(f"the proxy did not start: {self.log.read_text()}")

    def request(self, method, path, body=None, token=None):
        """(status, body bytes) of one request, without the client."""
        headers = {"Authorization": f"Bearer {token}"} if token else {}
        req = urllib.request.Request(
            self.url + path, data=body, method=method, headers=headers
        )
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        try:
            with opener.open(req, timeout=60) as r:
                return r.status, r.read()
        except urllib.error.HTTPError as e:
            return e.code, e.read()
        except OSError:
            return 0, b""

    def get(self, path, token=None):
        return self.request("GET", path, token=token)

    def headers(self, path, token):
        """(status, Retry-After) of a GET with TOKEN."""
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=60)
        try:
            conn.request("GET", path, headers={"Authorization": f"Bearer {token}"})
            answer = conn.getresponse()
            answer.read()
            return answer.status, answer.getheader("Retry-After")
        finally:
            conn.close()

    def declare(self, method, path, length, token=None):
        """The status of a request that declares LENGTH bytes of body and sends none."""
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=30)
        try:
            conn.putrequest(method, path)
            conn.putheader("Content-Length", str(length))
            if token:
                conn.putheader("Authorization", f"Bearer {token}")
            conn.endheaders()
            return conn.getresponse().status
        finally:
            conn.close()


def actions(
    repository, run, run_number, attempt=1, ref="refs/heads/main", workflow=WORKFLOW
):
    """The variables GitHub Actions sets in every job, which the identity provider falls back to
    without `id-token: write`."""
    return {
        "GITHUB_ACTIONS": "true",
        "GITHUB_SERVER_URL": "https://github.com",
        "GITHUB_REPOSITORY": repository,
        "GITHUB_REPOSITORY_ID": str(REPOS[repository]),
        "GITHUB_REF": ref,
        "GITHUB_WORKFLOW_REF": f"{repository}/{workflow}@{ref}",
        "GITHUB_EVENT_NAME": "push",
        "GITHUB_RUN_ID": str(run),
        "GITHUB_RUN_NUMBER": str(run_number),
        "GITHUB_RUN_ATTEMPT": str(attempt),
        "GITHUB_SHA": secrets.token_hex(20),
    }


def clean_env(extra=None):
    """This process's environment without libpq, GitHub or Actions variables, plus EXTRA."""
    env = {
        k: v
        for k, v in os.environ.items()
        if not k.startswith(("PG", "GITHUB_", "ACTIONS_", "DX_"))
    }
    env["PATH"] = f"{BIN.parent}{os.pathsep}{env.get('PATH', '')}"
    return {**env, **(extra or {})}


def install(directory):
    """A copy of the contract seikika-dx is built with, and its migrations, which a test can
    extend to stand for a newer client (`seikika-dx --contract FILE`)."""
    directory.mkdir(parents=True, exist_ok=True)
    shutil.copy(CONTRACT, directory / CONTRACT.name)
    shutil.copytree(CONTRACT.parent / "migrations", directory / "migrations")
    return directory


class Run:
    def __init__(self, dx, github, work):
        self.dx, self.github, self.work = dx, github, work
        self.rw, self.ro = dx.url("dx_rw"), dx.url("dx_ro")
        self.builds = 0

    def build(self, portal, env, directory=HERE):
        """`seikika report PORTAL --fixtures -o web` in a GitHub Actions environment: the
        report.json's bytes and the result."""
        self.builds += 1
        out = self.work / f"build-{self.builds}"
        done = subprocess.run(
            [
                BIN,
                "report",
                directory / portal,
                "--fixtures",
                "-o",
                "web",
                "--out",
                out,
            ],
            env=clean_env(env),
            capture_output=True,
            text=True,
            check=False,
        )
        report = out / "report.json"
        return (report if report.exists() else None), done

    def report(self, portal, env, directory=HERE):
        report, done = self.build(portal, env, directory)
        assert done.returncode == 0 and report, f"{portal}: {done.stderr[-600:]}"
        return report

    def fitting(self, url, *args, env=None, fitting=None):
        """seikika-dx ARGS, directly against the database at URL; FITTING is a directory
        holding a newer contract to run it with."""
        extra = {"DX_DATACLOUD_URL": url} if url else {}
        newer = ["--contract", fitting / CONTRACT.name] if fitting else []
        done = subprocess.run(
            [DXBIN, *newer, *map(str, args)],
            env=clean_env({**extra, **(env or {})}),
            capture_output=True,
            check=False,
        )
        return done.returncode, done.stdout, done.stderr.decode()

    def publish(self, report, *args, fitting=None, url=None):
        return self.fitting(url or self.rw, "publish", report, *args, fitting=fitting)

    def read(self, portal, publisher=ACME, url=None):
        return self.fitting(
            url or self.ro, "read", "--portal", portal, "--publisher", publisher
        )

    def contract(self, command, *args, url=None, file=CONTRACT):
        env = clean_env({"DX_DATACLOUD_URL": url or self.ro})
        args = (
            [*args, "--database-url-env", "DX_DATACLOUD_URL"]
            if command != "check"
            else args
        )
        done = subprocess.run(
            [BIN, "contract", command, file, *map(str, args)],
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
        return done.returncode, done.stdout + done.stderr

    def org(self, name, url=None, edit=None, env=None):
        """Build the organization's portal from a copy of the example, its manifest optionally
        edited, as org.yml does: the fitting installed next to the portal directory."""
        example = install(self.work / name / "example")
        shutil.copytree(HERE / "org", example / "org")
        if edit:
            manifest = example / "org" / "seikika.yaml"
            manifest.write_text(edit(manifest.read_text()))
        out = self.work / name / "out"
        done = subprocess.run(
            [BIN, "report", example / "org", "-o", "web", "--out", out],
            env=clean_env({"DX_DATACLOUD_URL": url or self.ro, **(env or {})}),
            capture_output=True,
            text=True,
            check=False,
        )
        assert done.returncode == 0, done.stderr[-800:]
        report = json.loads((out / "report.json").read_text())
        return out / "report.json", {c["key"]: c for c in report["children"]}

    def count(self, where="TRUE"):
        rows = self.dx.sql(
            f"SELECT count(*) FROM custom.seikika_publication WHERE {where}"
        )
        return int(rows[0][0])


def newer_client(work, name, migrations, columns=None):
    """A newer copy of the fitting: its contract with MIGRATIONS appended, as (id, sql, min
    writer, min reader), and COLUMNS {relation: [column]} declared."""
    directory = install(work / name)
    contract = directory / "schema-contract.yaml"
    text = contract.read_text()
    entries = ""
    for number, sql, writer, reader in migrations:
        (directory / "migrations" / f"{number:04d}_newer.sql").write_text(sql)
        entries += (
            f"  - id: {number}\n    file: migrations/{number:04d}_newer.sql\n"
            f"    description: migration {number} of a newer client\n"
            f"    minWriter: {writer}\n    minReader: {reader}\n"
        )
    text = text.replace("relations:\n", entries + "relations:\n", 1)
    for relation, added in (columns or {}).items():
        head = f"  {relation}:\n"
        start = text.index(head)
        end = text.find("\n  seikika_", start + len(head))
        end = len(text) if end < 0 else end + 1
        block = (
            text[start:end].rstrip("\n")
            + "".join(f"\n      - {c}" for c in added)
            + "\n"
        )
        text = text[:start] + block + text[end:]
    contract.write_text(text)
    return directory


def readme_sql():
    """The SQL blocks of the README, each after a `<!-- dx-sql: NAME -->` marker."""
    text = (HERE / "README.md").read_text()
    blocks = dict(
        re.findall(r"<!-- dx-sql: ([a-z-]+) -->\s*```sql\n(.*?)```", text, re.S)
    )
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
    start = next(
        i for i, line in enumerate(lines) if "name: Every team was read" in line
    )
    run = next(i for i in range(start, len(lines)) if lines[i].strip() == "run: |")
    indent = len(lines[run]) - len(lines[run].lstrip())
    body = []
    for line in lines[run + 1 :]:
        if line.strip() and len(line) - len(line.lstrip()) <= indent:
            break
        body.append(line)
    done = subprocess.run(
        ["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c", "\n".join(body)],
        env={**os.environ, "REPORT": str(report)},
        capture_output=True,
        text=True,
        check=False,
    )
    return done.returncode, done.stdout


def main():
    for tool in ("psql", "jq", "bash", "openssl", "git"):
        assert shutil.which(tool), f"{tool} is not installed"
    assert BIN.exists(), f"{BIN} is missing: cargo build -p seikika-cli"
    assert DXBIN.exists(), f"{DXBIN} is missing: cargo build -p seikika-dx"
    work = Path(tempfile.mkdtemp(prefix="seikika-dx-"))
    if RUNAS:
        os.chmod(work, 0o755)
    dx = DX(work)
    github = GitHub(work)
    try:
        dx.start()
        run(Run(dx, github, work))
    finally:
        for process in PROCESSES:
            process.kill()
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
    latest = {}  # portal -> the bytes acme's newest publication of it should have

    def stored(where):
        return dx.sql(
            f"SELECT publisher, portal, generation, attempt, via, repository, ref,"
            f" workflow, run_number FROM custom.seikika_publication WHERE {where}"
            " ORDER BY sequence"
        )

    # --- The contract file ----------------------------------------------------------------------

    @case("the schema contract checks offline, and an edited migration fails --against")
    def _():
        code, out = t.contract("check")
        assert code == 0 and "contract seikika-dx at level 1, 7 relations" in out, (
            code,
            out,
        )
        repo = install(work / "contract-git")
        git = ["git", "-C", repo, "-c", "user.name=t", "-c", "user.email=t@example.com"]
        subprocess.run([*git, "init", "-q"], check=True)
        subprocess.run([*git, "add", "."], check=True)
        subprocess.run([*git, "commit", "-qm", "v1"], check=True)
        sql = repo / "migrations" / "0001_v1.sql"
        sql.write_text(
            sql.read_text().replace("CHECK (attempt > 0)", "CHECK (attempt >= 0)")
        )
        code, out = t.contract(
            "check", "--against", "HEAD", file=repo / "schema-contract.yaml"
        )
        assert code == 1 and "migration.changed" in out, (code, out)
        guard = subprocess.run(
            [BIN, "contract", "guard", CONTRACT, "--as", "writer"],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        assert "seikika-contract:custom.seikika-dx" in guard, guard
        return "level 1; migration 1 edited: migration.changed, exit 1"

    # --- Identity -------------------------------------------------------------------------------

    reports = {}

    @case("seikika report stamps each team's report with its repository's identity")
    def _():
        reports["payments"] = t.report(
            "payments", actions("acme/payments", 7000010, 10)
        )
        reports["platform"] = t.report("platform", actions("acme/platform", 7100007, 7))
        latest.update({n: r.read_bytes() for n, r in reports.items()})
        payments = json.loads(latest["payments"])
        publisher = payments["publication"]["publisher"]
        assert publisher["id"] == ACME and publisher["via"] == "github-environment", (
            publisher
        )
        assert publisher["attributes"] == {
            **publisher["attributes"],
            "repository": "acme/payments",
            "ref": "refs/heads/main",
            "workflow": WORKFLOW,
            "event": "push",
            "run": "7000010",
            "attempt": "1",
        }, publisher
        levels = {
            n: {
                e: s["level"]
                for e, s in json.loads(b)["scores"]["repo-hygiene"].items()
            }
            for n, b in latest.items()
        }
        assert levels == {
            "payments": {
                "repository:acme/ledger": "bronze",
                "repository:acme/payments-api": "silver",
            },
            "platform": {
                "repository:acme/build-images": "none",
                "repository:acme/platform-infra": "silver",
            },
        }, levels
        return f"{ACME} via github-environment; payments silver + bronze, platform silver + none"

    @case("outside GitHub Actions a report names no publisher, and publish refuses it")
    def _():
        local = t.report("payments", {})
        assert "publisher" not in json.loads(local.read_bytes())["publication"]
        done = subprocess.run(
            [BIN, "identity", HERE / "payments"],
            env=clean_env(),
            capture_output=True,
            text=True,
            check=False,
        )
        assert done.returncode == 1, (done.returncode, done.stderr)
        done = subprocess.run(
            [BIN, "identity", HERE / "payments"],
            env=clean_env(actions("acme/payments", 1, 1)),
            capture_output=True,
            text=True,
            check=False,
        )
        assert done.returncode == 0 and json.loads(done.stdout)["id"] == ACME, (
            done.stdout
        )
        code, _, err = t.publish(local)
        assert code == 1 and "portal.identity" in err, (code, err)
        return "seikika identity exits 1 locally; publish exit 1 names portal.identity"

    @case(
        "before the first publish, read finds nothing and the read user cannot migrate"
    )
    def _():
        code, _, err = t.read("payments")
        assert code == 1 and "nothing is published yet" in err, (code, err)
        code, _, err = t.publish(reports["payments"], url=t.ro)
        assert code == 2 and "permission denied" in err, (code, err)
        code, out = t.contract("verify", "--as", "reader")
        assert code == 1 and "ledger.missing" in out, (code, out)
        return "read exit 1; publish as the read user exit 2; verify: ledger.missing"

    @case("the first publish migrates the contract and keys rows by publisher")
    def _():
        for name in ("payments", "platform"):
            code, _, err = t.publish(reports[name])
            assert code == 0 and "published" in err, err
        ledger = dx.sql(
            "SELECT contract, id, min_writer, min_reader, sha256"
            " FROM custom.seikika_dx_migrations"
        )
        file = sha256((CONTRACT.parent / "migrations" / "0001_v1.sql").read_bytes())
        assert ledger == [["seikika-dx", "1", "1", "1", file]], ledger
        rows = stored("TRUE")
        assert rows == [
            [
                ACME,
                "payments",
                "7000010",
                "1",
                "github-environment",
                "acme/payments",
                "refs/heads/main",
                WORKFLOW,
                "10",
            ],
            [
                PLATFORM,
                "platform",
                "7100007",
                "1",
                "github-environment",
                "acme/platform",
                "refs/heads/main",
                WORKFLOW,
                "7",
            ],
        ], rows
        counts = dx.sql(
            "SELECT (SELECT count(*) FROM custom.seikika_level),"
            " (SELECT count(*) FROM custom.seikika_rule_outcome)"
        )
        assert counts == [["4", "16"]], counts
        for role, url in (("reader", t.ro), ("writer", t.rw)):
            code, out = t.contract("verify", "--as", role, url=url)
            assert code == 0 and "store is at level 1" in out, (role, code, out)
        return "ledger seikika-dx 1 with the file's SHA-256; verify as reader and writer: ok"

    @case(
        "in a job with id-token: write, the publisher comes from a verified OIDC token"
    )
    def _():
        portal = work / "oidc"
        shutil.copytree(HERE / "payments", portal / "payments")
        shutil.copytree(HERE / "shared", portal / "shared")
        manifest = portal / "payments" / "seikika.yaml"
        text = manifest.read_text()
        assert "identity: {provider: github}" in text, (
            "the payments manifest changed shape"
        )
        manifest.write_text(
            text.replace(
                "identity: {provider: github}",
                f"identity: {{provider: github, issuer: '{github.issuer}'}}",
            )
        )
        reports["oidc"] = t.report(
            "payments",
            github.job(actions("acme/payments", 7000011, 11)),
            directory=portal,
        )
        raw = reports["oidc"].read_bytes()
        assert json.loads(raw)["publication"]["publisher"]["via"] == "github-oidc"
        code, _, err = t.publish(reports["oidc"])
        assert code == 0 and "(github-oidc)" in err, err
        latest["payments"] = raw
        code, out, err = t.read("payments")
        assert code == 0 and out == raw, err
        dump = "\n".join(
            "\t".join(r)
            for r in dx.sql("SELECT p::text FROM custom.seikika_publication p")
        )
        assert github.issued, "no token was requested"
        for token in github.issued:
            assert token.encode() not in raw and token not in dump, "a token was kept"
            assert token.split(".")[2] not in dump
        return f"via github-oidc; {len(github.issued)} token(s) issued, none in the report or rows"

    @case(
        "a token GitHub did not sign, or signed for another audience, fails seikika report"
    )
    def _():
        portal = work / "oidc"
        forgeries = {
            "a stranger's key": dict(
                signer=Key(work, "key-1")
            ),  # same kid, another key
            "another audience": dict(aud="sts.amazonaws.com"),
        }
        for what, how in forgeries.items():
            signer = how.pop("signer", None)
            github.signer = signer or github.key
            try:
                job = github.job(actions("acme/payments", 7000099, 99), **how)
                report, done = t.build("payments", job, directory=portal)
            finally:
                github.signer = github.key
            assert done.returncode != 0 and report is None, (what, done.returncode)
            assert "portal identity" in done.stderr, (what, done.stderr[-300:])
        return "; ".join(forgeries) + ": seikika report fails, no report.json"

    @case("read prints each team's newest publication byte for byte")
    def _():
        for name in ("payments", "platform"):
            code, out, err = t.read(name, ACME if name == "payments" else PLATFORM)
            assert code == 0 and out == latest[name], f"{name}: {err}"
        return "payments (github-oidc) and platform (github-environment)"

    @case(
        "another repository publishing the same portal name lands under its own publisher"
    )
    def _():
        reports["evil"] = t.report("payments", actions("evil/payments", 9000001, 1))
        code, _, err = t.publish(reports["evil"])
        assert code == 0, err
        assert [r[:2] for r in stored(f"publisher = '{EVIL}'")] == [[EVIL, "payments"]]
        code, out, _ = t.read("payments")
        assert out == latest["payments"], "acme's read changed"
        code, out, _ = t.read("payments", EVIL)
        assert out == reports["evil"].read_bytes()
        _, children = t.org("org-evil")
        child = children["payments"]
        assert child["source"]["status"] == "fresh", child["source"]
        assert child["digest"] == sha256(latest["payments"]), (
            "the org read another publication"
        )
        return f"evil/payments' rows are under {EVIL}; the org still reads acme's"

    @case(
        "a row relabelled to another publisher is refused by read and by the org's pin"
    )
    def _():
        columns = (
            "portal, generation, attempt, via, repository, ref, workflow, event,"
            " run_number, commit_sha, report_sha256, report"
        )
        dx.as_rw(
            f"INSERT INTO custom.seikika_publication (publisher, {columns})"
            f" SELECT '{ACME}', {columns} FROM custom.seikika_publication"
            f" WHERE publisher = '{EVIL}'"
        )
        code, _, err = t.read("payments")
        assert code == 1 and f"its report names {EVIL}" in err, (code, err)
        dx.as_rw(
            f"DELETE FROM custom.seikika_publication WHERE publisher = '{ACME}'"
            " AND generation = 9000001"
        )
        code, out, _ = t.read("payments")
        assert code == 0 and out == latest["payments"]

        def mispoint(
            text,
        ):  # the payments source reads evil's publications; its pin stays acme
            command = f"        - --publisher\n        - {ACME}\n"
            assert text.count(command) == 1, "the org manifest changed shape"
            return text.replace(command, f"        - --publisher\n        - {EVIL}\n")

        _, children = t.org("org-mispointed", edit=mispoint)
        source = children["payments"]["source"]
        assert source["status"] == "unavailable", source
        assert f"published by {EVIL}, not the pinned {ACME}" in source.get(
            "error", ""
        ), source
        return "read exit 1; a source reading another publisher: refused by the pin"

    @case(
        "the org's pin refuses a publication from another branch until main publishes"
    )
    def _():
        feature = t.report(
            "payments", actions("acme/payments", 7000012, 12, ref="refs/heads/feature")
        )
        code, _, err = t.publish(feature)
        assert code == 0, err
        _, children = t.org("org-branch")
        source = children["payments"]["source"]
        assert source["status"] == "unavailable", source
        assert (
            "ref refs/heads/feature, not the pinned refs/heads/main" in source["error"]
        ), source
        reports["main"] = t.report("payments", actions("acme/payments", 7000013, 13))
        code, _, err = t.publish(reports["main"])
        assert code == 0, err
        latest["payments"] = reports["main"].read_bytes()
        _, children = t.org("org-main")
        assert children["payments"]["source"]["status"] == "fresh", children["payments"]
        return "refs/heads/feature: unavailable; main's next run: fresh"

    # --- Ordering -------------------------------------------------------------------------------

    @case("a run that finishes after a newer run is not published")
    def _():
        late = t.report("payments", actions("acme/payments", 7000005, 5))
        code, _, err = t.publish(late)
        assert code == 0 and "not published" in err, (code, err)
        code, out, _ = t.read("payments")
        assert out == latest["payments"], "the late run replaced the newer one"
        return err.strip()

    @case("a re-run replaces its earlier attempt; a late earlier attempt does not")
    def _():
        rerun = t.report("payments", actions("acme/payments", 7000013, 13, attempt=2))
        code, _, err = t.publish(rerun)
        assert code == 0, err
        rows = dx.sql(
            f"SELECT attempt FROM custom.seikika_publication WHERE publisher = '{ACME}'"
            " AND generation = 7000013"
        )
        assert rows == [["2"]], rows
        latest["payments"] = rerun.read_bytes()
        code, out, _ = t.read("payments")
        assert out == latest["payments"]
        code, _, err = t.publish(reports["main"])
        assert code == 0 and "not published" in err, (code, err)
        code, _, err = t.publish(rerun)
        assert code == 0 and "already published" in err, (code, err)
        other = work / "rerun-other.json"
        other.write_bytes(latest["payments"] + b" ")
        code, _, err = t.publish(other)
        assert code == 1 and "different report" in err, (code, err)
        return "attempt 2 replaced 1; attempt 1 late: skipped; same attempt, other bytes: exit 1"

    @case("8 concurrent publishes all succeed and the newest run is current")
    def _():
        jobs = [("payments", "acme/payments", 7000020 + i, 20 + i) for i in range(4)]
        jobs += [("platform", "acme/platform", 7100020 + i, 20 + i) for i in range(4)]
        built = [(t.report(p, actions(r, run, n)), p, n) for p, r, run, n in jobs]
        with concurrent.futures.ThreadPoolExecutor(8) as pool:
            results = list(pool.map(lambda b: t.publish(b[0]), built))
        assert all(code == 0 for code, _, _ in results), [r[2] for r in results if r[0]]
        current = dx.sql(
            "SELECT portal, run_number FROM custom.seikika_v1_publications"
            " WHERE current AND publisher <> $$" + EVIL + "$$ ORDER BY portal"
        )
        assert current == [["payments", "23"], ["platform", "23"]], current
        for report, portal, n in built:
            if n == 23:
                latest[portal] = report.read_bytes()
        skipped = sum("not published" in err for _, _, err in results)
        return f"8 exit 0 ({skipped} skipped as stale); run 23 is current for each team"

    @case(
        "--keep prunes old generations, and deleting a publication cascades to its rows"
    )
    def _():
        for i in range(3):
            report = t.report("platform", actions("acme/platform", 7100040 + i, 40 + i))
            code, _, err = t.publish(report, "--keep", 2)
            assert code == 0, err
        latest["platform"] = report.read_bytes()
        kept = dx.sql(
            f"SELECT run_number FROM custom.seikika_publication"
            f" WHERE publisher = '{PLATFORM}' ORDER BY 1"
        )
        assert kept == [["41"], ["42"]], kept
        orphans = dx.sql(
            "SELECT count(*) FROM custom.seikika_level l WHERE NOT EXISTS (SELECT 1"
            " FROM custom.seikika_publication p WHERE (p.publisher, p.portal,"
            " p.generation) = (l.publisher, l.portal, l.generation))"
        )
        assert orphans == [["0"]], orphans
        return "platform keeps runs 41 and 42; no orphaned levels"

    # --- Audit and DX's side --------------------------------------------------------------------

    @case("audit checks current publications and finds rows changed behind them")
    def _():
        code, _, err = t.fitting(t.ro, "audit")
        assert code == 1 and f"scored by {ACME} and {EVIL}" in err, (code, err)
        dx.as_rw(f"DELETE FROM custom.seikika_publication WHERE publisher = '{EVIL}'")
        code, _, err = t.fitting(t.ro, "audit")
        assert code == 0, err
        dx.as_rw(
            "UPDATE custom.seikika_level SET level = 'silver', level_rank = 2"
            " WHERE entity_key = 'acme/ledger'"
        )
        code, out, err = t.fitting(t.ro, "audit", env={"GITHUB_ACTIONS": "true"})
        assert code == 1 and "seikika_level does not match the stored report" in err, (
            code,
            err,
        )
        assert f"::warning title=DX publication::{ACME} payments".encode() in out, out
        heal = t.report("payments", actions("acme/payments", 7000031, 31))
        code, _, err = t.publish(heal)
        assert code == 0, err
        latest["payments"] = heal.read_bytes()
        code, _, err = t.fitting(t.ro, "audit")
        assert code == 0, err
        return "two publishers of one entity: exit 1; a level edited: exit 1, warning; republish heals"

    sql = readme_sql()

    @case("README: the level check gives PASS, WARN and FAIL as DX expects")
    def _():
        got = {
            i: scorecard_check(dx, sql["level-check"], i)
            for i in (
                "payments-api",
                "ledger",
                "platform-infra",
                "build-images",
                "billing",
            )
        }
        assert got == {
            "payments-api": ("PASS", "silver"),
            "ledger": ("WARN", "bronze"),
            "platform-infra": ("PASS", "silver"),
            "build-images": ("FAIL", "none"),
            "billing": ("FAIL", "not scored by Seikika"),
        }, got
        dx.as_rw(
            "UPDATE custom.seikika_publication SET published_at = published_at - INTERVAL"
            f" '9 days' WHERE publisher = '{PLATFORM}'"
        )
        status, output = scorecard_check(dx, sql["level-check"], "platform-infra")
        dx.as_rw(
            "UPDATE custom.seikika_publication SET published_at = published_at + INTERVAL"
            f" '9 days' WHERE publisher = '{PLATFORM}'"
        )
        assert status == "WARN" and output.startswith("silver (stale"), (status, output)
        return (
            "silver PASS, bronze WARN, none and unscored FAIL, 9 days old WARN (stale)"
        )

    @case("README: the rule check reports the failing rule's evidence")
    def _():
        got = {
            i: scorecard_check(dx, sql["rule-check"], i)
            for i in ("payments-api", "ledger", "billing")
        }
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
        expected = [
            ["silver", "2", "4", "5.0"],
            ["bronze", "1", "1", "10.0"],
            ["none", "1", "2", "40.0"],
        ]
        assert got == expected, got
        return "silver 5.0 h, bronze 10.0 h, none 40.0 h median to merge"

    @case("README: the daily trend counts each portal's last publication of the day")
    def _():
        got = dx.sql(sql["trend"], user="dx_ro")
        today = dx.sql("SELECT CURRENT_DATE")[0][0]
        assert got == [
            [today, "silver", "2"],
            [today, "bronze", "1"],
            [today, "none", "1"],
        ], got
        return f"{today}: 2 silver, 1 bronze, 1 none"

    # --- The organization's portal --------------------------------------------------------------

    @case(
        "the organization's portal reads both teams from DX, pinned to their publishers"
    )
    def _():
        report, children = t.org("org")
        assert sorted(children) == ["payments", "platform"], sorted(children)
        for name, child in children.items():
            source = child["source"]
            assert source["status"] == "fresh", (name, source)
            assert source["transport"] == "command", source
            assert source["publisher"]["id"] in (ACME, PLATFORM), source
            assert child["digest"] == sha256(latest[name]), name
        code, out = org_gate(report)
        assert code == 0 and "::warning" not in out, (code, out)
        return "2 children fresh, digests equal the teams' report.json; the gate passes"

    # --- A proxy in front of DX -----------------------------------------------------------------

    # The proxy holds the read_write credential alone. Teams present an OIDC ID token minted for
    # it, from the same GitHub Actions job that built the report, and hold no credential.
    audience = "https://dx-proxy.acme.example"
    proxy = Proxy(
        work,
        github,
        t.rw,
        f"""
audience: {audience}
issuers:
  - {{provider: github, issuer: ISSUER, authority: github.com}}
publishers:
  - id: {ACME}
    portals: [payments]
    attributes: {{ref: refs/heads/main, workflow: {WORKFLOW}, event: push}}
  - id: {PLATFORM}
    portals: [platform]
    attributes: {{ref: refs/heads/main, workflow: {WORKFLOW}, event: push}}
readers:
  - id: {ORG}
    attributes: {{ref: refs/heads/main}}
keep: 90
""",
    )

    oidc = work / "oidc"  # payments with the stand-in issuer, from the id-token case above

    def built(job):
        return t.report("payments", job, directory=oidc)

    def through(job, *args):
        """seikika-dx ARGS sent to the proxy from JOB, with no database credential."""
        done = subprocess.run(
            [DXBIN, *map(str, args), "--url", proxy.url, "--audience", audience],
            env=clean_env(job),
            capture_output=True,
            check=False,
        )
        return done.returncode, done.stdout, done.stderr.decode()

    def token(job, aud=audience):
        """The OIDC token JOB's request token gets for AUD, as the client asks for one."""
        bearer = job["ACTIONS_ID_TOKEN_REQUEST_TOKEN"]
        return github.token({"aud": aud, **github.jobs[bearer]})

    @case("the proxy migrates, is ready, and a team publishes through it with no credential")
    def _():
        assert proxy.get("/readyz")[0] == 200, proxy.log.read_text()
        # The policy checks without the database, as CI would before a deploy.
        check = [DXBIN, "serve", "--check", "--policy"]
        done = subprocess.run([*check, proxy.policy], env=clean_env(), capture_output=True)
        assert done.returncode == 0 and b"2 publisher(s)" in done.stderr, done
        typo = work / "typo-policy.yaml"
        typo.write_text(proxy.policy.read_text().replace(ACME, "github:github.example/1"))
        done = subprocess.run([*check, typo], env=clean_env(), capture_output=True)
        assert done.returncode == 2 and b"no issuer in the policy vouches" in done.stderr, done
        job = github.job(actions("acme/payments", 7000050, 50))
        report = built(job)
        code, _, err = through(job, "publish", report)
        assert code == 0 and "published payments as " + ACME + " (github-oidc)" in err, (code, err)
        latest["payments"] = report.read_bytes()
        row = stored(f"publisher = '{ACME}' AND generation = 7000050")
        assert row == [[ACME, "payments", "7000050", "1", "github-oidc", "acme/payments",
                        "refs/heads/main", WORKFLOW, "50"]], row
        assert "DX_DATACLOUD_URL" not in job, "the job held the database's credential"
        return err.strip()

    @case("the proxy refuses requests without a valid token minted for it")
    def _():
        job = github.job(actions("acme/payments", 7000051, 51))
        report = built(job).read_bytes()
        assert proxy.request("POST", "/v1/publications", report)[0] == 401
        assert proxy.get("/v1/audit")[0] == 401
        now = int(time.time())
        claims = github.jobs[job["ACTIONS_ID_TOKEN_REQUEST_TOKEN"]]
        bad = {
            "a token for seikika report": token(job, aud="seikika"),
            "an expired token": github.token({"aud": audience, **claims, "iat": now - 900,
                                              "nbf": now - 900, "exp": now - 600}),
            "a token not signed by the issuer": token(job)[:-8] + "AAAAAAAA",
            "not a token": "not.a.token",
        }
        other = Key(work, "key-other")
        github.signer = other
        try:
            bad["a key the issuer does not publish"] = token(job)
        finally:
            github.signer = github.key
        for what, value in bad.items():
            status, body = proxy.request("POST", "/v1/publications", report, token=value)
            assert status == 401, (what, status, body)
        assert stored("generation = 7000051") == [], "a refused token stored a row"
        done = subprocess.run(
            [DXBIN, "audit", "--url", "http://dx-proxy.example"],
            env=clean_env({"DX_ID_TOKEN": token(job)}),
            capture_output=True,
            text=True,
            check=False,
        )
        assert done.returncode == 2 and "not HTTPS" in done.stderr, done.stderr
        return f"no token, {', '.join(bad)}: 401; http:// to another host: exit 2"

    @case("the proxy holds each publisher to its policy: repository, portal, branch, event")
    def _():
        attempts = {
            "a repository the policy does not name": (
                github.job(actions("evil/payments", 7000052, 52)), "payments",
                f"{EVIL} may not publish here"),
            "another team's portal": (
                github.job(actions("acme/payments", 7000053, 53)), "platform",
                "may publish payments, not platform"),
            "a feature branch": (
                github.job(actions("acme/payments", 7000054, 54, ref="refs/heads/feature")),
                "payments", "ref is refs/heads/feature, not refs/heads/main"),
            "a pull request": (
                github.job({**actions("acme/payments", 7000055, 55),
                            "GITHUB_EVENT_NAME": "pull_request"}),
                "payments", "event is pull_request, not push"),
        }
        for what, (job, portal, message) in attempts.items():
            report = built(job)
            if portal == "platform":
                # A payments job's token with a report that names the platform portal.
                text = json.loads(report.read_bytes())
                text["publication"]["portal"] = "platform"
                report.write_text(json.dumps(text))
            code, _, err = through(job, "publish", report)
            assert code == 1 and message in err, (what, code, err)
        assert stored("generation BETWEEN 7000052 AND 7000055") == []
        return f"{len(attempts)} refused with exit 1, nothing stored"

    @case("a report must agree with the token it is sent with")
    def _():
        evil = built(github.job(actions("evil/payments", 7000056, 56)))
        acme = github.job(actions("acme/payments", 7000057, 57))
        code, _, err = through(acme, "publish", evil)
        assert code == 1 and f"the report names {EVIL}, but the token is {ACME}'s" in err, (code, err)
        earlier = built(github.job(actions("acme/payments", 7000058, 58)))
        code, _, err = through(acme, "publish", earlier)
        assert code == 1 and "the report says run 7000058, but the token says 7000057" in err, (
            code, err)
        assert stored("generation BETWEEN 7000056 AND 7000058") == []
        return "another publisher's report and another run's report: exit 1"

    @case("a replayed token can publish only its own run's report, once")
    def _():
        job = github.job(actions("acme/payments", 7000059, 59))
        report = built(job)
        stolen = token(job)
        status, body = proxy.request("POST", "/v1/publications", report.read_bytes(), stolen)
        assert status == 201, (status, body)
        latest["payments"] = report.read_bytes()
        status, body = proxy.request("POST", "/v1/publications", report.read_bytes(), stolen)
        assert status == 200 and json.loads(body)["outcome"] == "already", (status, body)
        forged = json.loads(report.read_bytes())
        forged["scores"] = {}
        status, body = proxy.request(
            "POST", "/v1/publications", json.dumps(forged).encode(), stolen
        )
        assert status == 409 and b"different report" in body, (status, body)
        code, out, err = t.read("payments")
        assert code == 0 and out == latest["payments"], err
        return "the same bytes: already; other bytes for that run: 409"

    @case("only readers read through the proxy, and they get the same bytes and audit")
    def _():
        org = github.job(actions("acme/org", 7000060, 60))
        code, out, err = through(org, "read", "--portal", "payments", "--publisher", ACME)
        assert code == 0 and out == latest["payments"], (code, err)
        team = github.job(actions("acme/payments", 7000061, 61))
        code, _, err = through(team, "read", "--portal", "payments", "--publisher", ACME)
        assert code == 1 and f"{ACME} may not read here" in err, (code, err)
        code, _, err = through(org, "read", "--portal", "billing", "--publisher", ACME)
        assert code == 1 and "published no portal billing" in err, (code, err)
        via_proxy = through(org, "audit")
        direct = t.fitting(t.ro, "audit")
        assert via_proxy[0] == direct[0] and via_proxy[2] == direct[2], (via_proxy, direct)
        return f"reader: same bytes; publisher: exit 1; audit exit {direct[0]} both ways"

    @case("the organization's portal reads every team through the proxy")
    def _():
        org = github.job(actions("acme/org", 7000062, 62))
        passed = ["GITHUB_ACTIONS", "ACTIONS_ID_TOKEN_REQUEST_URL",
                  "ACTIONS_ID_TOKEN_REQUEST_TOKEN", "SSL_CERT_FILE", "NO_PROXY"]

        def via_proxy(text):
            text = text.replace(
                "        - read\n",
                f"        - read\n        - --url\n        - {proxy.url}\n"
                f"        - --audience\n        - {audience}\n",
            )
            return text.replace("env: [DX_DATACLOUD_URL]", f"env: [{', '.join(passed)}]")

        report, children = t.org("org-proxy", url="postgres://nobody@127.0.0.1:1/none",
                                 edit=via_proxy, env=org)
        for name in ("payments", "platform"):
            source = children[name]["source"]
            assert source["status"] == "fresh", (name, source)
        assert children["payments"]["digest"] == sha256(latest["payments"])
        return "both teams fresh, read with the org job's token, no database URL"

    @case("too large a report is refused before it is stored, and only after the token")
    def _():
        job = github.job(actions("acme/payments", 7000063, 63))
        over = 16 * 1024 * 1024 + 1
        status = proxy.declare("POST", "/v1/publications", over, token(job))
        assert status == 413, status
        status = proxy.declare("POST", "/v1/publications", over)
        assert status == 401, status
        assert stored("generation = 7000063") == []
        return "with a token: 413; without: 401"

    @case("a caller over its limit gets 429, and an issuer that is down gives 503, not 401")
    def _():
        # A second proxy with room for two requests a minute, which also trusts an issuer that
        # is not listening.
        down = f"https://127.0.0.1:{next(p for p in range(18490, 18590) if free(p))}"
        small = Proxy(
            work,
            github,
            t.rw,
            f"""
audience: {audience}
issuers:
  - {{provider: github, issuer: ISSUER, authority: github.com}}
  - {{provider: github, issuer: {down}, authority: github.example}}
publishers:
  - id: {ACME}
    portals: [payments]
readers:
  - id: {ORG}
    attributes: {{ref: refs/heads/main}}
limits: {{requestsPerMinute: 2}}
""",
            name="limited",
        )
        org = github.job(actions("acme/org", 7000064, 64))
        try:
            reader = token(org)
            got = [small.headers("/v1/audit", reader) for _ in range(3)]
            assert [s for s, _ in got] == [200, 200, 429], got
            assert 1 <= int(got[2][1]) <= 60, got
            bearer = org["ACTIONS_ID_TOKEN_REQUEST_TOKEN"]
            elsewhere = github.token({"aud": audience, **github.jobs[bearer], "iss": down})
            status, retry = small.headers("/v1/audit", elsewhere)
            assert status == 503 and retry is not None and int(retry) >= 1, (status, retry)
            # The outage is remembered: the next request does not wait on the issuer again.
            started = time.monotonic()
            assert small.headers("/v1/audit", elsewhere)[0] == 503
            assert time.monotonic() - started < 2, "the proxy retried a down issuer at once"
        finally:
            small.process.terminate()
            small.process.wait(timeout=30)
        return f"third audit: 429, Retry-After {got[2][1]}; issuer down: 503, Retry-After {retry}"

    @case("the proxy logs every request and never a token or the credential, and stops on SIGTERM")
    def _():
        proxy.process.terminate()
        assert proxy.process.wait(timeout=30) == 0, proxy.log.read_text()
        log = proxy.log.read_text()
        lines = [json.loads(line) for line in log.splitlines() if line.startswith("{")]
        assert any(r.get("status") == 403 for r in lines), log[-600:]
        served = [r for r in lines if r.get("route") in ("publish", "read", "audit")]
        assert all("ms" in r and r.get("request") for r in served), served[:2]
        assert len({r["request"] for r in served}) == len(served), "request ids repeat"
        for token_ in github.issued:
            assert token_ not in log and token_.split(".")[2] not in log, "a token was logged"
        assert "rw-pw" not in log and "dx_rw" not in log, "the credential was logged"
        return f"{len(lines)} JSON lines; exit 0 on SIGTERM"

    # --- The contract evolves -------------------------------------------------------------------

    note = newer_client(
        work,
        "client-2",
        [
            (
                2,
                (
                    "ALTER TABLE custom.seikika_level ADD COLUMN note TEXT;\n"
                    "CREATE OR REPLACE VIEW custom.seikika_v1_levels AS\n"
                    "SELECT p.publisher, p.portal, p.generation, p.published_at, p.repository, p.current,\n"
                    "       l.scorecard, l.entity, l.entity_kind, l.entity_key, l.level, l.level_rank,\n"
                    "       s.level_count, l.note\n"
                    "FROM custom.seikika_v1_publications p\n"
                    "JOIN custom.seikika_scorecard s\n"
                    "  ON s.publisher = p.publisher AND s.portal = p.portal AND s.generation = p.generation\n"
                    "JOIN custom.seikika_level l\n"
                    "  ON l.publisher = s.publisher AND l.portal = s.portal AND l.generation = s.generation\n"
                    " AND l.scorecard = s.scorecard;\n"
                ),
                1,
                1,
            )
        ],
        {"seikika_level": ["note text"], "seikika_v1_levels": ["note text"]},
    )

    @case(
        "a newer client applies an additive migration 2; the old client still writes and reads"
    )
    def _():
        code, out = t.contract("check", file=note / "schema-contract.yaml")
        assert code == 0 and "at level 2" in out, (code, out)
        report = t.report("payments", actions("acme/payments", 7000072, 72))
        code, _, err = t.publish(report, fitting=note)
        assert code == 0, err
        ledger = dx.sql(
            "SELECT id, min_writer, min_reader FROM custom.seikika_dx_migrations"
            " ORDER BY id"
        )
        assert ledger == [["1", "1", "1"], ["2", "1", "1"]], ledger
        report = t.report("payments", actions("acme/payments", 7000073, 73))
        code, _, err = t.publish(report)
        assert code == 0, err
        latest["payments"] = report.read_bytes()
        code, out, err = t.read("payments")
        assert code == 0 and out == latest["payments"], err
        code, out = t.contract("verify", "--as", "reader")
        assert code == 0 and "store is at level 2" in out, (code, out)
        return "ledger 1, 2; the level-1 fitting publishes and reads; verify: ok at store level 2"

    breaking = newer_client(
        work,
        "client-3",
        [
            (2, (note / "migrations" / "0002_newer.sql").read_text(), 1, 1),
            (
                3,
                "COMMENT ON TABLE custom.seikika_publication IS 'writers below 3 must stop';\n",
                3,
                1,
            ),
        ],
        {"seikika_level": ["note text"], "seikika_v1_levels": ["note text"]},
    )

    @case(
        "a migration 3 with minWriter 3 refuses the old client's publish, not its reads"
    )
    def _():
        report = t.report("payments", actions("acme/payments", 7000074, 74))
        code, _, err = t.publish(report, fitting=breaking)
        assert code == 0, err
        latest["payments"] = report.read_bytes()
        late = t.report("payments", actions("acme/payments", 7000075, 75))
        code, _, err = t.publish(late)
        assert code == 1 and "needs a writer at contract level 3" in err, (code, err)
        # A proxy built at level 1 refuses to start rather than serve publishers it would fail.
        serve = subprocess.run(
            [DXBIN, "serve", "--policy", proxy.policy, "--listen", "127.0.0.1:0"],
            env=clean_env({"DX_DATACLOUD_URL": t.rw}),
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )
        assert serve.returncode == 1 and "contract level 3" in serve.stderr, serve.stderr
        code, out, err = t.read("payments")
        assert code == 0 and out == latest["payments"], err
        code, out = t.contract("verify", "--as", "writer", url=t.rw)
        assert code == 1 and "ledger.newer" in out, (code, out)
        code, _, err = t.fitting(t.ro, "audit")
        assert code == 0, err
        return "level-3 client publishes; level-1 publish exit 1; level-1 read and audit work"

    @case("an edited ledger checksum is refused")
    def _():
        dx.as_rw(
            "UPDATE custom.seikika_dx_migrations SET sha256 = repeat('0', 64) WHERE id = 1"
        )
        code, _, err = t.read("payments")
        assert code == 1 and "migration 1 of seikika-dx drifted" in err, (code, err)
        code, out = t.contract("verify", "--as", "reader")
        assert code == 1 and "ledger.drift" in out, (code, out)
        code, _, err = t.publish(reports["main"], fitting=breaking)
        assert code == 1 and "ledger.drift" in err, (code, err)
        file = sha256((CONTRACT.parent / "migrations" / "0001_v1.sql").read_bytes())
        dx.as_rw(
            f"UPDATE custom.seikika_dx_migrations SET sha256 = '{file}' WHERE id = 1"
        )
        code, out, _ = t.read("payments")
        assert code == 0 and out == latest["payments"]
        return "read, verify and publish: exit 1; restored: read works"

    @case("a view column retyped behind the contract makes verify refuse")
    def _():
        view = (
            "CREATE VIEW custom.seikika_v1_rule_outcomes AS SELECT l.publisher, l.portal,"
            " l.generation, l.published_at, l.repository, l.current, l.scorecard, l.entity,"
            " l.entity_key, o.rule, o.outcome, o.evidence{} AS evidence"
            " FROM custom.seikika_v1_levels l JOIN custom.seikika_rule_outcome o"
            " ON o.publisher = l.publisher AND o.portal = l.portal"
            " AND o.generation = l.generation AND o.scorecard = l.scorecard"
            " AND o.entity = l.entity;"
        )
        dx.as_rw("DROP VIEW custom.seikika_v1_rule_outcomes;" + view.format("::jsonb"))
        code, refused = t.contract("verify", "--as", "reader")
        assert code == 1 and "evidence is jsonb, not text" in refused, (code, refused)
        dx.as_rw("DROP VIEW custom.seikika_v1_rule_outcomes;" + view.format(""))
        code, out = t.contract("verify", "--as", "reader")
        assert code == 0, out
        return refused.strip().split(": ", 2)[-1]

    @case("a tampered publication makes that team unavailable; the rest still deploy")
    def _():
        dx.as_rw(
            "UPDATE custom.seikika_publication SET report = report || '\\x20'::bytea"
            f" WHERE publisher = '{ACME}' AND generation = 7000074"
        )
        report, children = t.org("org-tampered")
        source = children["payments"]["source"]
        assert source["status"] == "unavailable" and "SHA-256" in source.get(
            "error", ""
        ), source
        assert children["platform"]["source"]["status"] == "fresh", children["platform"]
        code, out = org_gate(report)
        assert code == 0 and "::warning title=payments not read::" in out, (code, out)
        return "payments unavailable with a warning, platform fresh"

    @case("when no team can be read, the organization workflow stops before deploying")
    def _():
        dx.as_rw(
            f"DELETE FROM custom.seikika_publication WHERE publisher = '{PLATFORM}'"
        )
        report, _ = t.org("org-none")
        code, out = org_gate(report)
        assert code == 1 and "::error::" in out and out.count("::warning") == 2, (
            code,
            out,
        )
        return "two warnings, then exit 1"

    # --- Errors ---------------------------------------------------------------------------------

    @case("a wrong password fails without naming the host, user or password")
    def _():
        bad = dx.url("dx_ro", password="not-the-password")
        code, _, err = t.read("payments", url=bad)
        assert code == 2 and "***" in err, (code, err)
        for secret in ("dx_ro", "127.0.0.1", "not-the-password"):
            assert secret not in err, f"{secret!r} in {err!r}"
        code, _, err = t.publish(
            reports["main"], url=dx.url("dx_rw", password="not-the-pw")
        )
        assert code == 2, (code, err)
        for secret in ("dx_rw", "127.0.0.1", "not-the-pw"):
            assert secret not in err, f"{secret!r} in {err!r}"
        report, _ = t.org("org-denied", url=bad)
        text = report.read_text()
        assert "dx_ro" not in text and "not-the-password" not in text, (
            "the org report leaks"
        )
        return err.strip()[:110]

    @case("with sslmode=verify-full the fitting checks DX's certificate, and refuses another")
    def _():
        data = dx.dir / "data"
        for name in ("leaf.pem", "leaf.key"):
            shutil.copy(work / "tls" / name, data / name)
            os.chmod(data / name, 0o600)
            if RUNAS:
                shutil.chown(data / name, "postgres")
        for setting in ("ssl = on", "ssl_cert_file = 'leaf.pem'", "ssl_key_file = 'leaf.key'"):
            dx.sql(f"ALTER SYSTEM SET {setting}", db="postgres")
        dx.sql("SELECT pg_reload_conf()", db="postgres")
        time.sleep(0.5)
        base = dx.url("dx_ro").replace("?sslmode=disable", "")
        trusted = f"{base}?sslmode=verify-full&sslrootcert={github.ca}"
        code, _, err = t.fitting(trusted, "verify", "--as", "reader")
        assert code == 0, err
        # No root that signed it: the system's, which do not include the stand-in's CA.
        code, _, err = t.fitting(f"{base}?sslmode=verify-full", "verify", "--as", "reader")
        assert code == 2 and "certificate" in err and "ro-pw" not in err, (code, err)
        untrusted = err.strip()
        # An omitted mode must reject the same untrusted certificate.
        code, _, err = t.fitting(base, "verify", "--as", "reader")
        assert code == 2 and "certificate" in err and "ro-pw" not in err, (code, err)
        # An explicit choice still allows encryption without identity verification.
        code, _, err = t.fitting(f"{base}?sslmode=require", "verify", "--as", "reader")
        assert code == 0, err
        # libpq's spelling of the same: the system's roots, not a file named system.
        code, _, err = t.fitting(f"{base}?sslmode=verify-full&sslrootcert=system", "verify")
        assert code == 2 and "invalid peer certificate" in err, (code, err)
        return f"with the CA: ok; require: ok; system roots: {untrusted.split(': ', 3)[-1][:60]}"

    @case(
        "bad input is refused with exit 2 before the database; an unknown portal exits 1"
    )
    def _():
        big = work / "big.json"
        big.write_bytes(b'{"scores": {}, "pad": "' + b"x" * (16 * 1024 * 1024) + b'"}')
        junk = work / "junk.json"
        junk.write_text('{"portal": "x"}')
        nojson = work / "nojson.json"
        nojson.write_text("not json")
        noportal = work / "noportal.json"
        noportal.write_text('{"scores": {}, "publication": {"portal": "Bad Name"}}')
        forged = work / "forged-id.json"
        forged.write_text(
            json.dumps(
                {
                    "scores": {},
                    "publication": {
                        "portal": "payments",
                        "publisher": {"id": "acme/payments", "via": "x"},
                    },
                }
            )
        )
        refusals = {
            "over 16 MiB": (["publish", big], "16777216 bytes"),
            "not JSON": (["publish", nojson], "is not JSON"),
            "not a report": (["publish", junk], "not a Seikika report"),
            "no portal name": (["publish", noportal], "no valid publication.portal"),
            "a malformed publisher": (["publish", forged], "is not a portal identity"),
            "a malformed --publisher": (
                ["read", "--portal", "payments", "--publisher", "acme/payments"],
                "not a portal identity",
            ),
            "a malformed --portal": (
                ["read", "--portal", "Pay", "--publisher", ACME],
                "not a portal name",
            ),
        }
        for what, (args, message) in refusals.items():
            code, _, err = t.fitting(t.rw, *args)
            assert code == 2 and message in err, (what, code, err)
        code, _, err = t.fitting(
            None, "read", "--portal", "payments", "--publisher", ACME
        )
        assert code == 2 and "DX_DATACLOUD_URL" in err, (code, err)
        code, _, err = t.fitting("mysql://x@y/z", "audit")
        assert code == 2 and "postgres://" in err, (code, err)
        closed = next(p for p in range(55520, 55600) if free(p))
        code, _, _ = t.read("payments", url=dx.url("dx_ro", port=closed))
        assert code == 2
        code, _, err = t.read("billing")
        assert code == 1 and "published no portal billing" in err, (code, err)
        return f"{len(refusals) + 3} exit 2; an unknown portal exit 1"


if __name__ == "__main__":
    sys.exit(main())
