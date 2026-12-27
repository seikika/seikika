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
APPROVED = "89cf7af374dbb560051e4a3d49a0ea8c3fdd6f091dd890ceb8bcc3775207885c"
APPROVED_MODEL = "7f7a59b990cd2d06e7054779eefaab40194b1070a9b2cd8c808d2f1a683586cb"
APPROVED_OPERATIONS = "d4b1609b5e8216f5a995a2f4153dad49c5d4c6f8433e9a1107ce9f638bfa5570"


def require_proofs(statements, names, model):
    digest = sha256(statements + json.dumps(sorted(names)).encode()).hexdigest()
    if model != APPROVED_MODEL:
        raise ValueError(f"review Lean definitions behind the claims: {model}")
    if digest != APPROVED:
        raise ValueError(f"review the theorem obligations and checked names: {digest}")


def require_bindings(operations, checked):
    for name, row in operations.items():
        if not row["claims"] or set(row["claims"]) - checked:
            raise ValueError(f"{name} lacks a checked model claim")
    # Bind each claim to its reviewed behavior, implementation, evidence and limits.
    encoded = json.dumps(operations, sort_keys=True, separators=(",", ":")).encode()
    digest = sha256(encoded).hexdigest()
    if digest != APPROVED_OPERATIONS:
        raise ValueError(f"review operation-to-theorem bindings: {digest}")


def correspondence(tables, write=False):
    paths = {
        "rollup": ROOT / "verification/tests/rollup.json",
        "rollback": ROOT / "examples/action-playground/lean.json",
        "federation": ROOT / "crates/seikika-org/src/peers/federation.json",
        "peers": ROOT / "crates/seikika-org/src/peers/heartbeat.json",
    }
    if tables.keys() != paths.keys():
        raise ValueError("incomplete Lean correspondence inventory")
    for name, path in paths.items():
        lines = [json.dumps(row) for row in tables[name]]
        data = ("[\n  " + ",\n  ".join(lines) + "\n]\n").encode()
        if write:
            path.write_bytes(data)
        elif path.read_bytes() != data:
            raise ValueError(f"review Lean correspondence for {name} and regenerate with score.py vectors")


def proofs(write=False):
    raw = subprocess.check_output([sys.executable, "-B", "proof.py", "--standards",
                                   ROOT / "verification/standards"], cwd=SPEC)
    result = json.loads(raw)
    require_proofs((SPEC / "Statements.lean").read_text(encoding="utf-8").encode(),
                   result["checked"], result["model_sha256"])
    checked = set(result["checked"])
    require_bindings(inventory(), checked)
    correspondence(result["correspondence"], write)
    record("lean", result["required"], len(checked), 0)


def replays():
    inventory()
    directory = os.environ.get("OPENCLAUSE_REPLAY_DIR")
    for name, reader in (("public", compare), ("internal", replay)):
        result = json.loads((Path(directory) / f"{name}.json").read_bytes()) if directory else reader()
        require_report(name, result)
        record(name, PINS[name][0], result["count"], len(result["differences"]))


def gate():
    subprocess.run([sys.executable, "-B", HERE / "ablation.py", "--check-controls"], check=True)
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
    {"proof": proofs, "vectors": lambda: proofs(write=True), "replay": replays, "gate": gate}[sys.argv[1]]()
