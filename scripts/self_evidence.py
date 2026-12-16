#!/usr/bin/env python3
"""Publish same-job inputs for this repository's report, tree and assessment queue.

Only the workflow chooses the producers and the expected subjects. A new directory
outside the checkout keeps the raw traces private and isolates failed attempts.
"""

import argparse
from concurrent.futures import CancelledError, ThreadPoolExecutor, as_completed
from datetime import datetime, timezone
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import signal
import subprocess
import sys
from threading import Event
import time
from uuid import uuid4

import yaml

from rust_coverage import CRATES, ROOT


def revision() -> str:
    for name in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR"):
        if name in os.environ:
            raise ValueError(f"unset {name} to publish from the measured checkout")
    if subprocess.check_output(["git", "status", "--porcelain", "--untracked-files=all"]):
        raise ValueError("publish evidence from a clean checkout")
    return subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()


def rosters(rust_only: bool) -> dict:
    """Select independently of each tool's findings and actual output."""
    sources = {"rust-coverage": {"crate-coverage": [f"crate:{name}" for name in CRATES]}}
    if rust_only:
        return sources
    shell_specs = runpy.run_path(str(ROOT / "scripts/check-shell.py"))["PATHSPECS"]
    shell = subprocess.check_output(["git", "ls-files", "-z", "--", *shell_specs]).decode().split("\0")
    python = json.loads((ROOT / ".seikika/maintained-python.json").read_text())["subjects"]
    sources.update({
        "maintainer-shell": {"file": [f"file:{p}" for p in shell if p]},
        "maintainer-python": {"maintainer-python": python},
        "py-coverage": {"package-coverage": ["standard-package:packages/infrastructure/seikika-package.yaml"]},
        "js-coverage": {"js-coverage": ["js-coverage:npm/report-ui/package.json", "js-coverage:package.json"]},
    })
    return sources


def task_digest(name: str, subject: str, expected: dict) -> str:
    """Bind this checkout's producer, selection and toolchain without logging environment values."""
    probes = {
        "rust-coverage": [["rustc", "-vV"], ["cargo", "--version"]],
        "maintainer-shell": [["shellcheck", "--version"], ["shfmt", "--version"]],
        "maintainer-python": [["ruff", "--version"]],
        "py-coverage": [["coverage", "--version"]],
        "js-coverage": [["node", "--version"]],
    }
    versions = [subprocess.check_output(cmd, text=True) for cmd in probes[name]]
    settings = {k: os.environ.get(k) for k in (
        "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_TARGET", "RUSTC_WRAPPER",
        "CARGO_PROFILE_TEST_DEBUG", "CARGO_PROFILE_TEST_OPT_LEVEL", "NODE_OPTIONS",
    )}
    identity = [name, subject, expected, versions, sys.version, settings]
    return sha256(json.dumps(identity, sort_keys=True).encode()).hexdigest()


def rust_command() -> list[str]:
    """Run the portal job directly to keep LCOV and successful per-crate stderr."""
    portal = yaml.safe_load((ROOT / ".seikika/standards/coverage.yaml").read_text())
    matches = [c for c in portal["connectors"] if c["name"] == "rust-coverage"]
    job = {"name": "crate-coverage", "command": ["python3", "scripts/rust_coverage.py"],
           "parse": "ndjson", "kinds": ["crate-coverage"]}
    config = {"name": "rust-coverage", "root": ".", "jobs": [job]}
    if (len(matches) != 1 or matches[0].get("package") != "builtin:runner"
            or matches[0].get("runtime") != "in-image" or matches[0].get("config") != config
            or matches[0].get("records") != job["kinds"]):
        raise ValueError("rust-coverage producer changed in coverage.yaml; update the LCOV publisher")
    return matches[0]["config"]["jobs"][0]["command"]


def rust_output(dest: Path, stop: Event) -> bytes:
    """Apply the live connector timeout and stop Cargo descendants on cancellation."""
    key = "SEIKIKA_REPORT_CONNECTOR_TIMEOUT_SECS"
    raw = os.environ.get(key, "900")
    if not raw.isascii() or not raw.removeprefix("+").isdigit() or not 0 < int(raw) < 2**32:
        raise ValueError(f"{key} must be a positive 32-bit integer")
    command = [*rust_command(), "--lcov-dir", str(dest / "lcov")]
    deadline = time.monotonic() + int(raw)
    with subprocess.Popen(command, stdout=subprocess.PIPE, start_new_session=True) as child:
        try:
            while not stop.is_set():
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise ValueError(f"rust-coverage timed out after {raw}s")
                try:
                    output, _ = child.communicate(timeout=min(remaining, 1))
                except subprocess.TimeoutExpired:
                    continue
                if child.returncode:
                    raise subprocess.CalledProcessError(child.returncode, command)
                return output
            raise CancelledError()
        finally:
            if child.returncode is None:
                try:
                    if hasattr(os, "killpg"):
                        os.killpg(child.pid, signal.SIGKILL)
                    else:
                        child.kill()
                except ProcessLookupError:
                    pass


def collect(name: str, dest: Path, stop: Event) -> list[dict]:
    if stop.is_set():
        raise CancelledError()
    if name == "rust-coverage":
        output = rust_output(dest, stop)
    else:
        command = ["seikika", "connector", "records", "--portal", ".seikika", "--name", name]
        output = subprocess.check_output(command)
    return [json.loads(line) for line in output.splitlines()]


def capture(dest: Path, subject: str, name: str, expected: dict, stop: Event) -> dict:
    started = time.monotonic()
    task = task_digest(name, subject, expected)
    records = collect(name, dest, stop)
    if task != task_digest(name, subject, expected):
        raise ValueError(f"{name}: toolchain changed during collection")
    required = [(kind, key) for kind, keys in expected.items() for key in keys]
    actual = [(row["kind"], row["externalId"]) for row in records]
    if not required or sorted(required) != sorted(actual) or len(set(actual)) != len(actual):
        raise ValueError(f"{name}: expected {len(required)} distinct subjects, got {len(actual)} "
                         f"(missing {sorted(set(required) - set(actual))[:5]}, "
                         f"extra {sorted(set(actual) - set(required))[:5]})")
    attempt = str(uuid4())
    producer = "seikika-self-portal"
    receipt = {
        "format": "seikika-evidence/v1", "producer": producer, "attempt": attempt,
        "subject": subject, "task": task, "status": "completed", "records": records,
        "observedAt": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    }
    raw = json.dumps(receipt, separators=(",", ":")).encode()
    path = dest / f"{name}.json"
    path.write_bytes(raw)
    digest = sha256(raw).hexdigest()
    print(json.dumps({"event": "capture", "connector": name, "task": task, "sha256": digest,
                      "elapsedMs": round((time.monotonic() - started) * 1000),
                      "bytes": len(raw), "records": len(records)}), file=sys.stderr)
    return {
        "component": ".", "connector": name, "subject": subject, "task": task,
        "maxAgeSeconds": 7200, "expected": expected,
        "parts": [{"path": path.name, "sha256": digest, "producer": producer, "attempt": attempt}],
    }


def publish(dest: Path, rust_only: bool = False) -> None:
    """Finalize only after every producer succeeds, with a single atomic commit marker."""
    if dest.resolve().is_relative_to(ROOT):
        raise ValueError("publish outside the measured checkout")
    dest.mkdir(mode=0o700)
    subject = revision()
    stop = Event()
    with ThreadPoolExecutor(max_workers=3) as pool:
        jobs = [pool.submit(capture, dest, subject, name, expected, stop)
                for name, expected in rosters(rust_only).items()]
        try:
            for job in as_completed(jobs):
                job.result()
        except BaseException:
            stop.set()
            for job in jobs:
                job.cancel()
            raise
        sources = [job.result() for job in jobs]
    if revision() != subject:
        raise ValueError("checkout changed during collection")
    plan = {"format": "seikika-evidence-plan/v1", "mode": "mixed", "portal": "seikika",
            "checkout": subject, "sources": sources}
    draft = dest / "plan.tmp"
    draft.write_text(json.dumps(plan, indent=2) + "\n")
    draft.rename(dest / "plan.json")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--rust-only", action="store_true")
    args = parser.parse_args()
    destination = args.destination.resolve()
    os.chdir(ROOT)
    try:
        publish(destination, args.rust_only)
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode)
    except (ValueError, OSError) as error:
        sys.exit(str(error))
