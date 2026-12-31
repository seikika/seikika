"""Verify pinned Linux readers or send a synthetic inventory through an Actions artifact."""

import argparse
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from data_compat import SKIP, check_builds, demo, exchange, produce, replay

ROOT = Path(__file__).resolve().parents[1]
CLI = ROOT / "target/debug/seikika"
EXPECTED = {"service:api": "pass", "service:worker": "fail"}
ARCHIVE = "seikika-cli-x86_64-unknown-linux-gnu"
# The first readers for each v1 format. Changing the current release must
# never move these pins or replace the retained examples.
PINNED = {
    "0.13.0": "cf71c261de2bdcf9f4d0d2c66b2ef4841d852c0783e62ad65f83e9932c08a9a7",
    "0.14.0": "cbf50243072a5a4e4feb7f62d959e64b34a3062020e74c7d1556db31e100c8f7",
}

# Longest wait, in seconds, for the API rate limit to reset. The job stops after 30 minutes.
LONGEST_WAIT = 600
# Seconds between tries while GitHub answers 404 for an artifact.
ARTIFACT_WAITS = (5, 15, 40)


def verify(archive, expected):
    with archive.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != expected:
            raise ValueError(f"release archive checksum mismatch for {archive}")


def install(root, version):
    dest = root / version
    dest.mkdir()
    archive = dest / "cli.tar.xz"
    url = f"https://github.com/seikika/seikika/releases/download/v{version}/{ARCHIVE}.tar.xz"
    subprocess.run(
        [
            "curl",
            "--proto",
            "=https",
            "-fsSL",
            "--retry",
            "3",
            "--max-time",
            "90",
            "-o",
            archive,
            url,
        ],
        check=True,
    )
    verify(archive, PINNED[version])
    subprocess.run(
        ["tar", "-xJf", archive, "-C", dest, f"{ARCHIVE}/seikika"], check=True
    )
    return dest / ARCHIVE / "seikika"


def matrix(candidate):
    with tempfile.TemporaryDirectory() as work:
        subprocess.run(
            [
                sys.executable,
                "-B",
                ROOT / "scripts/data_compat.py",
                "--observation-cli",
                install(Path(work), "0.13.0"),
                "--dataset-cli",
                install(Path(work), "0.14.0"),
                "--candidate",
                candidate,
            ],
            check=True,
        )


def rate_limit_wait():
    # Reading the limit does not count against it.
    result = subprocess.run(
        ["gh", "api", "rate_limit", "--jq", ".resources.core | .remaining, .reset"],
        capture_output=True,
        text=True,
        timeout=30,
        check=True,
    )
    remaining, reset = map(int, result.stdout.split())
    # With calls left, either the limit has reset since or this was the secondary
    # limit, for which GitHub asks for a minute.
    return 60 if remaining else max(0, reset - int(time.time())) + 5


def read(origin, pin):
    # GitHub can answer 404 for a moment after the step that uploaded the artifact.
    for wait in ARTIFACT_WAITS if origin.get("kind") == "github" else ():
        try:
            return read_in_limit(origin, pin)
        except ValueError as error:
            if "artifact download: HTTP 404" not in str(error):
                raise
        print(f"GitHub does not serve the artifact yet. Retrying in {wait} seconds.", flush=True)
        time.sleep(wait)
    return read_in_limit(origin, pin)


def read_in_limit(origin, pin):
    # Every workflow shares the token's limit, so an unrelated burst can refuse this download.
    try:
        return read_once(origin, pin)
    except ValueError as error:
        if "rate limit exceeded" not in str(error):
            raise
        try:
            wait = rate_limit_wait()
        except subprocess.SubprocessError:
            raise error from None
        if wait > LONGEST_WAIT:
            raise ValueError(
                f"{error}\nThe limit resets in {wait} seconds, too long to wait here. Rerun this job after that."
            ) from error
        print(
            f"GitHub refused the download on a rate limit. Retrying once in {wait} seconds.",
            flush=True,
        )
        time.sleep(wait)
        return read_once(origin, pin)


def read_once(origin, pin):
    # Always use a cold cache and no local producer. Never pass the token
    # to the installer, legacy CLI, publisher or unrelated connectors.
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        (root / "seikika.yaml").write_text(demo.PORTAL)
        (root / "origin.json").write_text(json.dumps(origin))
        env = {"PATH": os.environ["PATH"], "SEIKIKA_CONNECTORS_DIR": str(root / "none")}
        if origin["kind"] == "github":
            env["GH_TOKEN"] = os.environ["GH_TOKEN"]
        result = subprocess.run(
            [
                CLI,
                "report",
                ".",
                "-o",
                "json",
                *SKIP,
                *replay(root / "cache", pin),
                "--dataset-origin",
                "origin.json",
            ],
            env=env,
            cwd=root,
            capture_output=True,
            text=True,
            timeout=90,
        )
        if (
            result.returncode == 2
            and not result.stdout
            and "dataset origin digest mismatch" in result.stderr
        ):
            return None
        if result.returncode:
            raise ValueError(f"unexpected dataset read failure: {result.stderr}")
        scores = json.loads(result.stdout)["scores"]["quality"]
        return {name: score["rules"]["critical"] for name, score in scores.items()}


def rehearse(origin, pin):
    if read(origin, pin) != EXPECTED:
        raise ValueError("expected API to pass and worker to fail")
    changed = ("0" if pin[0] != "0" else "1") + pin[1:]
    if read(origin, changed) is not None:
        raise ValueError("wrong digest reached scoring")
    print("Cold replay passed both decisions and refused an altered pin")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="operation", required=True)
    sub.add_parser("matrix").add_argument("--candidate", type=Path, default=CLI)
    adjacent = sub.add_parser("adjacent")
    adjacent.add_argument("stable", type=Path)
    adjacent.add_argument("version")
    adjacent.add_argument("candidate", type=Path)
    sub.add_parser("publish").add_argument("directory", type=Path)
    reader = sub.add_parser("read")
    reader.add_argument("artifact", type=int)
    reader.add_argument("pin")
    args = parser.parse_args()
    if args.operation == "matrix":
        matrix(args.candidate)
    elif args.operation == "adjacent":
        candidate = args.candidate.resolve(strict=True)
        stable = args.stable.resolve(strict=True)
        check_builds(candidate, [(stable, args.version)])
        exchange(stable, stable, candidate)
    elif args.operation == "publish":
        print(f"pin={produce(args.directory)}")
    else:
        rehearse(
            {
                "kind": "github",
                "repository": os.environ["GITHUB_REPOSITORY"],
                "artifactId": args.artifact,
            },
            args.pin,
        )


if __name__ == "__main__":
    main()
