"""Produce and require fresh assurance scores from the checkout under review."""

from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys

from check import PINS, ROOT, compare, inventory, replay, require_report

HERE = Path(__file__).resolve().parent
SPEC = ROOT / "openclausespec"


def record(name, expected, matched, problems):
    counts = dict(expected=expected, matched=matched, problems=problems)
    print(json.dumps(dict(type="record", kind="result", externalId="result:" + name,
                          data=dict(id=name, counts=counts))))


# Consumer approval binds the propositions to the complete set of checked names.
APPROVED = "c8eb478e6e8b503503b740695e18619ca6775035536712fe6a28bf9e73eb69d5"
APPROVED_MODEL = "f72c66c5ed427279cca2b92aadb171d5f872b40b1780b9d05a14d9f532967563"


def require_proofs(statements, names, model):
    digest = sha256(statements + json.dumps(sorted(names)).encode()).hexdigest()
    if model != APPROVED_MODEL:
        raise ValueError(f"review Lean definitions behind the claims: {model}")
    if digest != APPROVED:
        raise ValueError(f"review the theorem obligations and checked names: {digest}")


def proofs():
    raw = subprocess.check_output([sys.executable, "-B", "proof.py"], cwd=SPEC)
    result = json.loads(raw)
    require_proofs((SPEC / "Statements.lean").read_text(encoding="utf-8").encode(),
                   result["checked"], result["model_sha256"])
    checked = set(result["checked"])
    for operation, contract in inventory().items():
        if not contract["claims"] or set(contract["claims"]) - checked:
            raise ValueError(f"{operation} lacks a checked model claim")
    record("lean", result["required"], len(checked), 0)


def replays():
    inventory()
    directory = os.environ.get("OPENCLAUSE_REPLAY_DIR")
    for name, reader in (("public", compare), ("internal", replay)):
        result = json.loads((Path(directory) / f"{name}.json").read_bytes()) if directory else reader()
        require_report(name, result)
        record(name, PINS[name][0], result["count"], len(result["differences"]))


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
