#!/usr/bin/env python3
"""Run the synthetic customer pilot with a local Seikika release binary."""

import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import platform
import secrets
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from urllib.error import HTTPError

from host import JsonHandler, api, http_fixture, serve, wait_for

AREA = Path(__file__).resolve().parents[1]
EXAMPLE = AREA / "examples/inventory"
INITIAL = {
    "svc-001": "Payments API",
    "svc-002": "Catalog worker",
    "svc-003": "Alerts API",
}


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


class Inventory:
    def __init__(self):
        self.rows = INITIAL.copy()
        self.token = secrets.token_urlsafe(24)
        self.mode = "healthy"
        self.requests = Counter()
        self.failed_page = threading.Event()

    def reply(self, route, authorized):
        self.requests[route] += 1
        if not authorized or self.mode == "deny":
            return 403, {"error": "reader denied"}
        if route.startswith("/services/"):
            key = route.removeprefix("/services/")
            if self.mode == "outage":
                return 503, {"error": "offline"}
            if self.mode == "slow":
                time.sleep(3)
            if key not in self.rows:
                return 404, {"error": "absent"}
            return 200, {"id": key, "title": self.rows[key]}
        pages = {"/services": (0, 2), "/services?cursor=page-2": (2, 4)}
        if route not in pages:
            return 404, {}
        if self.mode == "second-page-outage" and route.endswith("page-2"):
            self.failed_page.set()
            return 503, {"error": "page unavailable"}
        start, stop = pages[route]
        items = [
            {"id": key, "title": self.rows[key]}
            for key in sorted(self.rows)[start:stop]
        ]
        return 200, {
            "items": items,
            "next": "page-2" if stop < len(self.rows) else None,
        }


def fixture(inventory):
    class Handler(JsonHandler):
        def do_GET(self):
            authorization = self.headers.get("Authorization")
            status, result = inventory.reply(
                self.path, authorization == "Bearer " + inventory.token
            )
            self.send_json(status, result)

    return http_fixture(Handler)


def file_sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as file:
        while chunk := file.read(1024 * 1024):
            digest.update(chunk)
    return digest.hexdigest()


def run(cli, work, inventory, fixture_url):
    binary = work / "bin/seikika-connector-inventory"
    binary.parent.mkdir()
    shutil.copy(EXAMPLE / "reader.py", binary)
    binary.chmod(0o755)
    sdk = AREA / "python/seikika_connector.py"
    shutil.copy(sdk, binary.parent)
    (work / "portal").mkdir()
    shutil.copy(EXAMPLE / "seikika.yaml", work / "portal")
    # Explicit child environment: the pilot cannot read real service credentials from the caller.
    env = {
        "PATH": os.pathsep.join([str(Path(sys.executable).parent), os.defpath]),
        "HOME": str(work),
        "SEIKIKA_CONNECTORS_DIR": str(binary.parent),
        "SEIKIKA_STATE_DIR": str(work / "state"),
        "PILOT_INVENTORY_URL": fixture_url,
        "SEIKIKA_SECRET_PILOT_READ_TOKEN": inventory.token,
        "PYTHONDONTWRITEBYTECODE": "1",
    }
    output = []
    checks = {}

    def cli_run(args, overrides=None):
        completed = subprocess.run(
            [cli, *args],
            env=env | (overrides or {}),
            cwd=work,
            text=True,
            capture_output=True,
            timeout=40,
        )
        output.extend([completed.stdout, completed.stderr])
        return completed

    def ok(args):
        completed = cli_run(args)
        require(
            completed.returncode == 0,
            "CLI failed: "
            + completed.stderr.replace(inventory.token, "[redacted]")[-500:],
        )
        return completed.stdout.strip()

    version = ok(["--version"])
    checks["manifest"] = ok(["validate", "portal"])
    kit = ok(
        [
            "connector",
            "test",
            "--name",
            "inventory",
            "--portal",
            "portal",
            "--",
            str(binary),
        ]
    )
    require("0 failed" in kit, "conformance kit failed")
    checks["conformance"] = kit.splitlines()[-1]

    drive = ["connector", "drive", "--kinds", "service", "--", str(binary)]
    cfg = {
        "SEIKIKA_CONNECTOR_CONFIG": json.dumps(
            {"url": fixture_url, "token": inventory.token}
        )
    }

    def drive_rows():
        result = cli_run(drive, cfg)
        require(result.returncode == 0, "drive failed")
        rows = [json.loads(line) for line in result.stdout.splitlines()]
        require(
            len(rows) == len(INITIAL) and all(row["kind"] == "service" for row in rows),
            "wrong kind or count",
        )
        mapped = {row["externalId"]: row["data"] for row in rows}
        require(
            mapped
            == {"inventory:" + k: {"id": k, "title": v} for k, v in INITIAL.items()},
            "unexpected records",
        )
        return sorted(mapped)

    before = inventory.requests.copy()
    checks["drive"] = drive_rows()
    require(
        inventory.requests - before
        == Counter({"/services": 1, "/services?cursor=page-2": 1}),
        "wrong scan routes",
    )
    inventory.mode = "second-page-outage"
    failed = cli_run(drive, cfg)
    require(failed.returncode != 0, "incomplete scan reported success")
    inventory.mode = "healthy"
    require(drive_rows() == checks["drive"], "scan recovery failed")
    checks["incomplete_scan"] = {
        "second_page_http": 503,
        "drive_exit": failed.returncode,
        "recovered_records": 3,
    }
    with serve(cli, work / "portal", work, env) as base:
        check_served(base, inventory, checks, output)
    output.append((work / "serve.log").read_text())
    require(
        all(inventory.token not in value for value in output),
        "fixture credential exposed in captured output",
    )
    checks["credential_scan"] = (
        "no token in captured CLI output, operator log, or portal API replies"
    )
    return {
        "host": version,
        "executable_sha256": file_sha256(Path(cli)),
        "sdk_sha256": file_sha256(sdk),
        "python": platform.python_version(),
        "platform": platform.system() + " " + platform.machine(),
        "checks": checks,
    }


def check_served(base, inventory, checks, output):
    def call(path, method="GET"):
        data = api(base, path, method)
        output.append(json.dumps(data))
        return data

    def title(key):
        return call("/v1/entities/service:" + key)["fields"]["title"]

    def mapped():
        labels = {key: title(key) for key in INITIAL}
        return labels if labels == INITIAL else None

    labels = wait_for(mapped, 20)
    checks["served"] = {"service:" + k: v for k, v in labels.items()}

    def refresh():
        reply = call("/v1/entities/service:svc-001/refresh", "POST")
        (command,) = reply["commands"]
        state = call(f"/v1/commands/{command}?wait=9")
        require(state["id"] == command, "command correlation mismatch")
        return {
            k: state[k]
            for k in ("id", "status", "counts", "errors", "snapshot")
            if k in state
        }

    for mode, code in [
        ("outage", "upstream"),
        ("deny", "permission"),
        ("slow", "timeout"),
    ]:
        inventory.mode = mode
        start = time.monotonic()
        state = refresh()
        duration = round(time.monotonic() - start, 3)
        require(
            state["status"] == "failed"
            and any(e["code"] == code for e in state.get("errors", [])),
            f"unexpected {mode} command status: {state}",
        )
        require(
            {key: title(key) for key in INITIAL} == INITIAL,
            "failed refresh changed catalog data",
        )
        checks[mode] = {
            "command": state,
            "elapsed_seconds": duration,
            "preserved_entities": 3,
        }

    inventory.mode = "healthy"
    inventory.rows["svc-001"] = "Payments gateway"
    before = inventory.requests.copy()
    recovered = refresh()
    require(
        recovered["status"] == "succeeded"
        and recovered["counts"] == {"records": 1, "not_found": 0},
        "recovery refresh failed",
    )
    item_reads = {
        path: count
        for path, count in (inventory.requests - before).items()
        if path.startswith("/services/")
    }
    require(item_reads == {"/services/svc-001": 1}, "refresh read an unrelated service")
    final = {k: title(k) for k in INITIAL}
    require(final == inventory.rows, "catalog did not reflect changed inventory")
    checks["recovery"] = {
        "command": recovered,
        "service:svc-001": final["svc-001"],
        "unrelated_unchanged": 2,
    }

    # Verify what the scheduled scan does with the row found only on page two.
    inventory.failed_page.clear()
    inventory.mode = "second-page-outage"
    require(
        inventory.failed_page.wait(35),
        "scheduled scan never reached the failed page",
    )
    # Keep the outage active across a second scan to observe the settled catalog.
    inventory.failed_page.clear()
    require(inventory.failed_page.wait(35), "scheduled scan did not retry")
    require(
        {k: title(k) for k in INITIAL} == final,
        "partial scan removed a known service",
    )
    checks["scheduled_partial_scan"] = {
        "page_two_returned_503_twice": True,
        "service:svc-003": title("svc-003"),
        "preserved_entities": 3,
    }
    del inventory.rows["svc-003"]
    inventory.rows["svc-004"] = "Audit queue"
    inventory.mode = "healthy"

    def reconciled():
        if title("svc-004") != "Audit queue":
            return False
        try:
            title("svc-003")
        except HTTPError as error:
            return error.code == 404
        return False

    wait_for(reconciled, 35)
    require(
        {key: title(key) for key in inventory.rows} == inventory.rows,
        "unexpected recovered inventory",
    )
    checks["scheduled_recovery"] = {
        "added": "service:svc-004",
        "removed": "service:svc-003",
        "removed_entity_http": 404,
        "unchanged_entities": 2,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--seikika", default=shutil.which("seikika"), help="path to the installed CLI"
    )
    args = parser.parse_args()
    if not args.seikika:
        parser.error("install seikika or pass --seikika")
    inventory = Inventory()
    with (
        tempfile.TemporaryDirectory(prefix="inventory-pilot-") as directory,
        fixture(inventory) as url,
    ):
        evidence = run(
            str(Path(args.seikika).resolve()), Path(directory), inventory, url
        )
    print(json.dumps(evidence, indent=2))


if __name__ == "__main__":
    main()
