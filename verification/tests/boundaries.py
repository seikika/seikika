"""Keep deployment and transport dependencies outside the portable library."""
import json
from pathlib import Path
import subprocess


def check(metadata, source):
    core, = [p for p in metadata["packages"] if p["name"] == "seikika-core"]
    allowed = {"base64", "hex", "ring", "saphyr-parser", "serde", "serde_json"}
    for dep in core["dependencies"]:
        if dep["kind"] == "dev":
            continue
        if dep["name"] not in allowed or dep.get("path") or dep.get("source") != "registry+https://github.com/rust-lang/crates.io-index":
            raise ValueError(f"review core dependency and adapter boundary: {dep['name']}")
    if any("custom-build" in t["kind"] for t in core["targets"]):
        raise ValueError("core must build without project build scripts")
    if "#![no_std]" not in source.splitlines() or "extern crate std" in source:
        raise ValueError("keep host I/O out of the verifier")


if __name__ == "__main__":
    data = subprocess.check_output(["cargo", "metadata", "--offline", "--locked", "--no-deps", "--format-version=1"])
    check(json.loads(data), Path("core/src/lib.rs").read_text())
