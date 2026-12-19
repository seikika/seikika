"""Read only deployment history and schedules through the installed Rust connector."""

import json
import os
import shutil
import subprocess


def check(ok, message):
    if not ok:
        raise ValueError(message)


def read_workers(scope, workers):
    if not workers:
        return []
    targets = {f"service-{i}@inventory": worker for i, worker in enumerate(workers)}
    config = dict(
        accountId=scope,
        token=os.environ["CLOUDFLARE_API_TOKEN"],
        targets=targets,
        includeSchedules=True,
    )
    kinds = ["worker-deployments", "worker-schedules"]
    frames = [
        dict(type="welcome", protocol="v1", features=[]),
        dict(type="command", command="resync", command_id="check", kinds=kinds),
    ]
    env = {
        k: os.environ[k]
        for k in ("HTTPS_PROXY", "HTTP_PROXY", "NO_PROXY", "SSL_CERT_FILE")
        if k in os.environ
    }
    env.update(
        SEIKIKA_CONNECTOR_CONFIG=json.dumps(config), SEIKIKA_CONNECTOR_PROTOCOL="v1"
    )
    binary = shutil.which("seikika-connector-cloudflare")
    check(binary, "missing Worker reader")
    run = subprocess.run(
        [binary],
        env=env,
        timeout=150,
        text=True,
        capture_output=True,
        input="".join(json.dumps(m) + "\n" for m in frames),
    )
    output = [json.loads(line) for line in run.stdout.splitlines()]
    check(
        run.returncode == 0
        and output[0]["type"] == "register"
        and output[-1]["type"] == "complete"
        and output[-1]["status"] == "succeeded",
        "incomplete Worker read",
    )
    complete = [m["kind"] for m in output if m["type"] == "snapshot_complete"]
    check(sorted(complete) == kinds, "missing completion")
    rows = [m for m in output if m["type"] == "record"]
    check(
        sorted((m["kind"], m["data"]["worker"]) for m in rows)
        == sorted((k, w) for k in kinds for w in workers),
        "missing Worker data",
    )
    return rows
