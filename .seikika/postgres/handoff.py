"""Exercise the actual release clients against one upgraded database and its restore."""

from contextlib import contextmanager
from hashlib import sha256
from http.client import HTTPConnection
import json
from pathlib import Path
import socket
import subprocess
import time

from database import CANDIDATE, PORTAL, PROFILE, ROOT, convergence, database, expect, issue, migrate, run, sql


@contextmanager
def server(db, build):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    with subprocess.Popen([build / "seikika", "serve", PORTAL, "--listen", f"127.0.0.1:{port}"],
                          env=db, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE) as proc:
        try:
            deadline = time.monotonic() + 15
            while time.monotonic() < deadline:
                if proc.poll() is not None:
                    raise RuntimeError(proc.stderr.read().decode()[-1000:])
                try:
                    ready = request(port, "/readyz")[0] == 200
                except ConnectionRefusedError:
                    ready = False
                if ready:
                    yield port
                    return
                time.sleep(.05)
            raise RuntimeError("startup deadline")
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()


def request(port, path, token=None, record=None):
    client = HTTPConnection("127.0.0.1", port, timeout=10)
    headers = {"Authorization": "Bearer " + token} if token else {"x-seikika-user": "dave"}
    try:
        if record:
            client.request("POST", path, json.dumps(record) + "\n", {**headers, "x-seikika-connector": "idp"})
        else:
            client.request("GET", path, headers=headers)
        response = client.getresponse()
        return response.status, response.read()
    finally:
        client.close()


def scopes(port, token, revoked=False):
    statuses = [request(port, "/v1/views/" + view, token)[0] for view in ("report", "home")]
    expect(statuses == ([401, 401] if revoked else [200, 403]), f"PAT decisions {statuses}")


def read(port, name, version=0):
    status, body = request(port, f"/v1/entities/user:erin?min_snapshot={version}")
    expect(status == 200 and json.loads(body)["fields"]["name"] == name,
            f"expected {name} at version {version}, status {status}")


def write(port, name):
    record = dict(type="record", kind="user", externalId="idp:user/erin",
                  data=dict(login="erin", name=name, email="erin@acme.example"))
    status, body = request(port, "/v1/ingest", record=record)
    expect(status == 202, f"ingest failed ({status})")
    version = json.loads(body)["input_version"]
    read(port, name, version)
    return version


def publish(db, build, generation):
    # Same offline fixture identity as the DX example. No external calls or OIDC credentials.
    env = dict(db, GITHUB_ACTIONS="true", GITHUB_SERVER_URL="https://github.com",
               GITHUB_REPOSITORY="example/payments", GITHUB_REPOSITORY_ID="12345",
               GITHUB_REF="refs/heads/main", GITHUB_EVENT_NAME="push", GITHUB_RUN_ATTEMPT="1",
               GITHUB_WORKFLOW_REF="example/payments/.github/workflows/check.yml@refs/heads/main",
               GITHUB_RUN_ID=str(generation), GITHUB_RUN_NUMBER=str(generation), GITHUB_SHA="a" * 40,
               SEIKIKA_CONNECTORS_DIR=str(CANDIDATE))
    out = Path(db["HOME"]) / f"report-{generation}"
    run(build / "seikika", "report", ROOT / "examples/dx-federation/payments", "--fixtures",
        "-o", "web", "--out", out, env=env)
    run(build / "seikika-dx", "publish", out / "report.json", env=db)
    return json.loads((out / "report.json").read_bytes())


def verify_dx(db, build, expected):
    answer = run(build / "seikika-dx", "read", "--portal", "payments",
                 "--publisher", "github:github.com/12345", env=db)
    expect(json.loads(answer) == expected, "DX report changed across handoff")
    run(build / "seikika-dx", "verify", "--as", "reader", env=db)
    expect(int(sql(db, "SELECT count(*) FROM custom.seikika_v1_levels WHERE current")) > 0,
            "DX current view empty")


def handoff(db, old, log):
    migrate(db, old)
    first = publish(db, old, 1)
    with server(db, old) as previous:
        run(old / "seikika", "push", PORTAL, "--url", f"http://127.0.0.1:{previous}", env=db)
        read(previous, "Erin Park")
        old_token = issue(db, old)
        scopes(previous, old_token)
        write(previous, "Old writer")
        log.append("release seed and scoped read")
        convergence(db)
        verify_dx(db, CANDIDATE, first)
        with server(db, CANDIDATE) as new:
            read(new, "Old writer")
            scopes(new, old_token)
            token = issue(db, CANDIDATE)
            scopes(previous, token)
            v = write(new, "Candidate writer")
            read(previous, "Candidate writer", v)
            v = write(previous, "Mixed writer")
            read(new, "Mixed writer", v)
            second = publish(db, CANDIDATE, 2)
            verify_dx(db, old, second)
            log.append("mixed writers and readers, both PAT scope checks, DX readback")
    with server(db, old) as previous:
        read(previous, "Mixed writer")
        scopes(previous, token)
        write(previous, "Rollback writer")
        third = publish(db, old, 3)
        log.append("rollback by binary, old write on advanced database")
    with server(db, CANDIDATE) as new:
        read(new, "Rollback writer")
        scopes(new, token)
        verify_dx(db, CANDIDATE, third)
        log.append("re-upgrade and readback")
    return token, third


def checkpoint(db):
    # Independent of pg_dump. Compare every row in both schemas without exporting credentials.
    names = sql(db, """SELECT format('%I.%I',schemaname,tablename) FROM pg_tables
                       WHERE schemaname IN ('custom','seikika') ORDER BY 1""").splitlines()
    return {name: sha256(sql(db, f"SELECT to_jsonb(t) FROM {name} t ORDER BY 1").encode()).hexdigest()
            for name in names}


def recovery(env, db, token, report, evidence):
    revoked = issue(db, CANDIDATE)
    digest = sha256(revoked.encode()).hexdigest()
    sql(db, f"UPDATE seikika.tokens SET revoked_at=now() WHERE token_hash='{digest}';")
    with server(db, CANDIDATE) as live:
        scopes(live, revoked, revoked=True)
        version = write(live, "At checkpoint")
    last_ack = time.time()
    original = checkpoint(db)
    backup = Path(env["HOME"]) / "snapshot.dump"
    run("pg_dump", "-Fc", "-Z0", "-f", backup, env=db)
    # Quiescent cutover. No more writes acknowledged after the external checkpoint.
    # Record an external checkpoint at the simulated outage, while writes
    # are fenced. Its state must still match the pre-dump acknowledgment.
    final = checkpoint(db)
    expect(original == final, "writes occurred during the quiescent backup")
    outage = time.time()
    checkpoints = [(last_ack, original), (outage, final)]
    start = time.monotonic()
    restored = database(env, "restored")
    run("pg_restore", "--exit-on-error", "-d", "restored", backup, env=restored)
    recovered_version = int(sql(restored, "SELECT max(version) FROM seikika.input_versions"))
    expect(recovered_version == version, "last acknowledged version missing")
    recovered = checkpoint(restored)
    covered = max((at for at, state in checkpoints if state == recovered), default=None)
    expect(covered is not None, "restore differs from the committed checkpoint")
    verify_dx(restored, CANDIDATE, report)
    with server(restored, CANDIDATE) as live:
        read(live, "At checkpoint", version)
        scopes(live, token)
        scopes(live, revoked, revoked=True)
        expect(write(live, "After restore") > version, "input sequence did not advance")
    with server(restored, CANDIDATE) as live:
        read(live, "After restore")
    elapsed = time.monotonic() - start
    evidence.update(backup=sha256(backup.read_bytes()).hexdigest(), checkpoint=original,
                    last_acknowledged_version=version, restored_version=recovered_version,
                    last_ack_unix=last_ack, checkpoint_unix=covered, outage_unix=outage,
                    seconds=elapsed, missing_seconds=outage - covered)
    limits = PROFILE["recovery"]
    return dict(state_verified=True, objectives_met=elapsed <= limits["max_seconds"]
                and evidence["missing_seconds"] <= limits["max_missing_seconds"])
