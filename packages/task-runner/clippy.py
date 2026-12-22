"""Emit a record for every workspace member after a successful all-targets Clippy run."""
import json
import os
from pathlib import Path
import subprocess
import sys


def cargo(root, *args):
    return subprocess.check_output(["cargo", *args, "--locked", "--offline"], cwd=root, text=True)


def collect(root):
    if os.environ.get("RUSTFLAGS") or os.environ.get("CARGO_ENCODED_RUSTFLAGS"):
        raise ValueError("review custom Rust flags")
    meta = json.loads(cargo(root, "metadata", "--no-deps", "--format-version", "1"))
    if Path(meta["workspace_root"]) != root or not meta["workspace_members"]:
        raise ValueError("expected workspace root")
    packages = {p["id"]: Path(p["manifest_path"]).relative_to(root).as_posix()
                for p in meta["packages"] if p["id"] in meta["workspace_members"]}
    raw = cargo(root, "clippy", "--workspace", "--all-targets", "--message-format=json")
    seen, warnings = set(), {key: set() for key in packages}
    events = [json.loads(line) for line in raw.splitlines()]
    for event in events:
        key = event.get("package_id")
        if key not in packages:
            continue
        if event["reason"] == "compiler-artifact":
            seen.add(key)
        if event["reason"] == "compiler-message" and event["message"]["level"] == "warning":
            warnings[key].add((event["message"].get("code") or {}).get("code", "compiler"))
    if seen != set(meta["workspace_members"]) or not events or not events[-1].get("success"):
        raise ValueError("incomplete Cargo artifacts")
    for key, path in sorted(packages.items()):
        yield {"type": "record", "kind": "crate", "externalId": "crate:" + path,
               "data": {"path": path, "warnings": sorted(warnings[key])}}


if __name__ == "__main__":
    for record in collect(Path(sys.argv[1]).resolve()):
        print(json.dumps(record))
