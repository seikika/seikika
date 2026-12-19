"""Compare a sparse edit in two temporary, in-memory Seikika servers."""

from contextlib import closing
from http.client import HTTPConnection
import json
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory
import time

PORTAL = """
apiVersion: seikika.com/v1alpha1
portal: {name: demo, owner: group:catalog, seikika: "0.5"}
connectors:
  - {name: inventory, package: builtin:fixture, runtime: in-image, records: [svc]}
kinds:
  - name: Service
    owner: group:catalog
    identityFrom: [connector:inventory]
    fields:
      active: {type: boolean}
      needed: {type: boolean, computed: "inbound.dependsOn.exists(s, s.active)"}
    relations: {dependsOn: {to: Service, many: true}}
    sources:
      default: [connector:inventory]
      fields: {active: [native, connector:inventory]}
    map:
      - from: inventory/svc
        id: record.id
        set: "{'active': record.active}"
        relations: {dependsOn: record.deps}
scorecards:
  - name: health
    kind: Service
    owner: group:catalog
    levels: [bronze]
    rules:
      - {name: live, level: bronze, check: "entity.active"}
"""
SERVICES = ("api", "db", "docs")


def seed(root):
    (root / "seikika.yaml").write_text(PORTAL, encoding="utf-8")
    (root / "fixtures").mkdir()
    with (root / "fixtures/inventory.ndjson").open("w", encoding="utf-8") as records:
        for name in SERVICES:
            record = {
                "type": "record",
                "kind": "svc",
                "externalId": "service:" + name,
                "data": {
                    "id": "service:" + name,
                    "active": True,
                    "deps": ["service:db"] if name == "api" else [],
                },
            }
            print(json.dumps(record), file=records)


def request(port, path, edit=None):
    with closing(HTTPConnection("127.0.0.1", port, timeout=12)) as conn:
        headers = {"x-seikika-user": "dave", "Content-Type": "application/json"}
        conn.request(
            "PUT" if edit else "GET",
            "/v1/entities/" + path,
            json.dumps(edit) if edit else None,
            headers,
        )
        response = conn.getresponse()
        body = response.read()
        if response.status != (202 if edit else 200):
            raise RuntimeError(f"{path} returned {response.status} {body!r}")
        return json.loads(body)


def snapshot(port, version):
    # Wait for the edited inputs to be published before comparing results.
    query = f"?min_snapshot={version}"
    return {
        name: {
            "fields": request(port, "service:" + name + query)["fields"],
            "cards": request(port, "service:" + name + "/scorecards" + query)[
                "scorecards"
            ],
        }
        for name in SERVICES
    }


def events(log):
    for line in log.read_text(encoding="utf-8").splitlines():
        try:
            yield json.loads(line)["fields"]
        except (json.JSONDecodeError, KeyError):
            continue  # The server may still be writing the final line.


def bound_port(server, log):
    deadline = time.monotonic() + 15
    while server.poll() is None and time.monotonic() < deadline:
        for event in events(log):
            match = re.search(
                r"serving .* on http://127\.0\.0\.1:(\d+) ", event.get("message", "")
            )
            if match:
                return int(match[1])
        time.sleep(0.05)
    raise RuntimeError("Server did not start\n" + log.read_text(encoding="utf-8"))


def reuse(report):
    """Read the current CLI's INFO diagnostics. Their text can change between builds."""
    if "mismatch: false" not in report or "bypassed: false" not in report:
        raise RuntimeError(f"Verification did not succeed. {report}")
    groups = re.findall(r"(\w+): Work \{ total: (\d+), reused: (\d+) \}", report)
    # The released CLI omits walks. This fixture has no paths, so only an
    # empty counter is equivalent to its absence.
    return " ".join(
        f"{name}={reused}/{total}"
        for name, total, reused in groups
        if (name, total, reused) != ("walks", "0", "0")
    )


def run(binary, mode, root):
    seed(root)
    # Inherit no database URL, connector credentials, proxy or store command.
    env = {
        "HOME": str(root),
        "PATH": str(root),
        "SEIKIKA_STATE_DIR": str(root),
        "SEIKIKA_AUTH_MODE": "dev",
        "SEIKIKA_CONNECTORS": "off",
        "SEIKIKA_DERIVATION": mode,
        "SEIKIKA_LOG_FORMAT": "json",
        "RUST_LOG": "info",
    }
    command = [binary, "serve", ".", "--fixtures", "--listen", "127.0.0.1:0"]
    log = root / "server.log"
    with (
        log.open("wb") as output,
        subprocess.Popen(
            command,
            cwd=root,
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=output,
            stderr=subprocess.STDOUT,
        ) as server,
    ):
        try:
            port = bound_port(server, log)
            before = snapshot(port, 0)
            edit = {"value": False, "reason": "Disable the API in the refresh example"}
            version = request(port, "service:api/native/active", edit)["input_version"]
            after = snapshot(port, version)
        finally:
            server.terminate()
            try:
                server.wait(timeout=3)
            except subprocess.TimeoutExpired:
                server.kill()

    reports = {
        event["version"]: reuse(event["report"])
        for event in events(log)
        if event.get("message") == "incremental derivation"
    }
    if mode == "verify" and (version not in reports or len(reports) != 2):
        raise RuntimeError(f"Expected cold and edit reports. Got {reports}")
    return (before, after), reports


def changes(before, after):
    for snapshot, active, live in ((before, True, "pass"), (after, False, "fail")):
        outcome = snapshot["api"]["cards"]["health"]["rules"]["live"]["outcome"]
        if (
            snapshot["api"]["fields"]["active"] is not active
            or snapshot["db"]["fields"]["needed"] is not active
            or outcome != live
        ):
            raise RuntimeError(f"Unexpected API or database state. {snapshot}")
    if before["docs"] != after["docs"]:
        raise RuntimeError("The unrelated service changed")
    print("api.active true -> false, health.live pass -> fail")
    print("db.needed true -> false")
    print("docs unchanged")


def main():
    binary = shutil.which("seikika")
    if not binary:
        raise SystemExit("Put the seikika development build on PATH first.")
    with TemporaryDirectory() as directory:
        full, baseline = run(Path(binary).resolve(), "full", Path(directory))
    with TemporaryDirectory() as directory:
        verify, reports = run(Path(binary).resolve(), "verify", Path(directory))
    if baseline or full != verify:
        raise RuntimeError(
            "Expected full recomputation and identical results in both modes"
        )
    changes(*verify)
    cold, edit = (reports[version] for version in sorted(reports))
    print(f"verify cold reused {cold}")
    print(f"verify edit reused {edit}")
    if (
        cold != "mappings=0/3 computed=0/3 outputs=0/3"
        or edit != "mappings=3/3 computed=1/3 outputs=1/3"
    ):
        raise RuntimeError("Unexpected reuse. Check the fixture and CLI version.")
    print("full and verify agree on all fields and scorecards")


if __name__ == "__main__":
    main()
