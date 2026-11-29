"""Allocate six blinded slots, run matched pairs, then disclose receipts after adjudication."""

import argparse
import concurrent.futures
import hashlib
import json
import secrets
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def write_new(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("x") as out:
        out.write(json.dumps(value, indent=2) + "\n")


def allocate(state, out):
    rows = []
    for block in range(1, 4):
        arms = ["scratch", "standard"]
        secrets.SystemRandom().shuffle(arms)
        rows.extend(
            dict(id="author-" + secrets.token_hex(4), arm=arm, block=block)
            for arm in arms
        )
    private = state / "allocation.json"
    write_new(private, rows)
    write_new(
        out / "assignment-commitment.json",
        {
            "sha256": hashlib.sha256(private.read_bytes()).hexdigest(),
            "slots": sorted(row["id"] for row in rows),
            "blocks": 3,
            "slotsPerBlock": 2,
        },
    )


def dispatch(a, rows):
    def run(row):
        args = [
            sys.executable,
            HERE / "runner.py",
            "--id",
            row["id"],
            "--revision",
            a.revision,
            "--packet",
            a.packet,
            "--binaries",
            a.binaries,
            "--pi",
            a.pi,
            "--state",
            a.state,
            "--out",
            a.out,
        ]
        if row["arm"] == "standard":
            args.extend(["--treatment", a.treatment])
        return subprocess.run(args).returncode

    failed = []
    for block in range(1, 4):
        pair = [row for row in rows if row["block"] == block]
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            for row, code in zip(pair, pool.map(run, pair), strict=True):
                if code:
                    failed.append(row["id"])
    if failed:
        raise SystemExit(
            "Infrastructure or custody error. Inspect these slots without unblinding: "
            + ", ".join(failed)
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["allocate", "dispatch", "disclose"])
    parser.add_argument("--state", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    for key in ["packet", "binaries", "pi", "treatment"]:
        parser.add_argument("--" + key, type=Path)
    parser.add_argument("--revision")
    a = parser.parse_args()
    if a.action == "allocate":
        allocate(a.state, a.out)
        return
    private = a.state / "allocation.json"
    rows = json.loads(private.read_text())
    commitment = json.loads((a.out / "assignment-commitment.json").read_text())
    if hashlib.sha256(private.read_bytes()).hexdigest() != commitment["sha256"]:
        raise ValueError("Allocation commitment mismatch")
    if a.action == "dispatch":
        if any(
            not getattr(a, k)
            for k in ["packet", "binaries", "pi", "treatment", "revision"]
        ):
            parser.error(
                "dispatch requires --packet --binaries --pi --treatment --revision"
            )
        dispatch(a, rows)
    else:
        receipts = a.out / "receipts"
        receipts.mkdir(exist_ok=False)
        for row in rows:
            shutil.copyfile(
                a.state / row["id"] / "receipt.json", receipts / (row["id"] + ".json")
            )
        shutil.copyfile(private, a.out / "allocation.json")


if __name__ == "__main__":
    main()
