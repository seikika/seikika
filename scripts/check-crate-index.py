#!/usr/bin/env python3
"""Compare publishable workspace archives to the crates.io sparse index."""

import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys


def workspace_archives():
    metadata = subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"],
        text=True,
    )
    metadata = json.loads(metadata)
    directory = Path(metadata["target_directory"]) / "package"
    archives = {}
    for pkg in metadata["packages"]:
        if pkg["publish"] == []:
            continue
        name, version = pkg["name"], pkg["version"]
        with (directory / f"{name}-{version}.crate").open("rb") as archive:
            digest = hashlib.file_digest(archive, "sha256").hexdigest()
        archives[name] = {"version": version, "sha256": digest}
    return archives


def pending_packages(archives):
    pending = []
    for name, expected in archives.items():
        if not re.fullmatch(r"[A-Za-z][A-Za-z0-9_-]*", name):
            raise ValueError(f"invalid package name {name}")
        lower = name.lower()
        if len(lower) < 3:
            prefix = str(len(lower))
        elif len(lower) == 3:
            prefix = f"3/{lower[0]}"
        else:
            prefix = f"{lower[:2]}/{lower[2:4]}"
        url = f"https://index.crates.io/{prefix}/{lower}"
        result = subprocess.check_output(
            [
                "curl",
                "--silent",
                "--show-error",
                "--retry",
                "3",
                "--max-time",
                "20",
                "--write-out",
                "\\n%{http_code}",
                url,
            ],
            text=True,
        )
        body, status = result.rsplit("\n", 1)
        if status not in ("200", "404"):
            raise ValueError(f"crates.io index returned HTTP {status} for {name}")
        entries = (
            [json.loads(line) for line in body.splitlines()] if status == "200" else []
        )
        if status == "200" and (
            not entries or any(item["name"] != name for item in entries)
        ):
            raise ValueError(f"invalid crates.io index for {name}")
        matches = [item for item in entries if item["vers"] == expected["version"]]
        if not matches:
            pending.append(name)
            continue
        if (
            len(matches) != 1
            or matches[0]["yanked"]
            or matches[0]["cksum"] != expected["sha256"]
        ):
            raise ValueError(
                f"{name}@{expected['version']} is yanked or differs from the verified archive"
            )
    return pending


def main():
    if sys.argv[1:] == ["plan"]:
        archives = workspace_archives()
        version = archives["seikika-cli"]["version"]
        if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
            raise ValueError(f"unexpected release version {version}")
        pending = pending_packages(archives)
        with open(os.environ["GITHUB_OUTPUT"], "a") as output:
            print(f"version={version}", file=output)
            print(
                "packages=" + " ".join(f"--package {name}" for name in pending),
                file=output,
            )
            print(
                "archives=" + json.dumps(archives, separators=(",", ":")), file=output
            )
    elif sys.argv[1:] == ["verify"]:
        archives = json.loads(os.environ["RELEASE_ARCHIVES"])
        if not archives or "seikika-cli" not in archives:
            raise ValueError("missing verified workspace archives")
        missing = pending_packages(archives)
        if missing:
            raise ValueError(
                "release versions absent from crates.io: " + ", ".join(missing)
            )
        print(f"Matched all {len(archives)} published crate checksums")
    else:
        raise SystemExit("expected plan or verify")


if __name__ == "__main__":
    main()
