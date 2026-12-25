"""Produce and require fresh assurance scores from the checkout under review."""

import json
from pathlib import Path
import subprocess
import sys

from check import ROOT, compare, inventory, replay

HERE = Path(__file__).resolve().parent
SPEC = ROOT / "openclausespec"


def record(name, expected, matched, problems):
    counts = dict(expected=expected, matched=matched, problems=problems)
    print(json.dumps(dict(type="record", kind="result", externalId="result:" + name,
                          data=dict(id=name, counts=counts))))


def proofs():
    raw = subprocess.check_output([sys.executable, "-B", "proof.py"], cwd=SPEC)
    result = json.loads(raw)
    checked = set(result["checked"])
    for operation, contract in inventory().items():
        if not contract["claims"] or set(contract["claims"]) - checked:
            raise ValueError(f"{operation} lacks a checked model claim")
    record("lean", result["required"], len(checked), 0)


def replays():
    inventory()
    for name, result in (("public", compare()), ("internal", replay())):
        if result["profile"] != (SPEC / "VERSION").read_text().strip():
            raise ValueError("different replay profile")
        n = result["count"]
        failures = len(result["differences"])
        record(name, n, n - failures, failures)


def gate():
    table = subprocess.check_output(["lean", "--run", "Ratchet.lean"], cwd=SPEC)
    if table != (ROOT / "crates/seikika-cli/tests/ratchet.json").read_bytes():
        raise ValueError("regenerate and review the Rust ratchet table")
    for command in ("validate", "test"):
        subprocess.run(["seikika", command, "."], cwd=HERE, check=True)
    report = json.loads(subprocess.check_output(
        ["seikika", "report", ".", "-o", "json"], cwd=HERE))
    for card, required in (("formal-verification", ["lean"]),
                           ("rewrite-readiness", ["public", "internal"])):
        scores = report["scores"][card]
        if set(scores) != {f"{card}:{name}" for name in required}:
            raise ValueError(f"unexpected {card} inventory: {list(scores)}")
        for key, row in scores.items():
            if row["level"] != "checked" or row["rules"]["complete"] != "pass":
                raise ValueError(f"{key}: {row}")
            print(key, row["level"])


if __name__ == "__main__":
    {"proof": proofs, "replay": replays, "gate": gate}[sys.argv[1]]()
