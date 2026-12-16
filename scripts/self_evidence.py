#!/usr/bin/env python3
"""Publish same-job inputs for this repository's report, tree and assessment queue.

Only the workflow chooses the producers and the expected subjects. A new directory
outside the checkout keeps the raw traces private and isolates failed attempts.
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import time
from uuid import uuid4

from rust_coverage import CRATES, ROOT


def revision() -> str:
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


def collect(name: str, dest: Path) -> list[dict]:
    if name == "rust-coverage":
        command = [sys.executable, "-B", "scripts/rust_coverage.py", "--lcov-dir", str(dest / "lcov")]
    else:
        command = ["seikika", "connector", "records", "--portal", ".seikika", "--name", name]
    output = subprocess.check_output(command)
    return [json.loads(line) for line in output.splitlines()]


def capture(dest: Path, subject: str, name: str, expected: dict) -> dict:
    started = time.monotonic()
    task = task_digest(name, subject, expected)
    records = collect(name, dest)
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
    with ThreadPoolExecutor(max_workers=3) as pool:
        jobs = [pool.submit(capture, dest, subject, name, expected)
                for name, expected in rosters(rust_only).items()]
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
