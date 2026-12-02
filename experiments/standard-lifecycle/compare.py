"""Summarize a frozen three-pair allocation and six independently graded JSON reports."""

import argparse
import json
import hashlib
import secrets
from pathlib import Path
from statistics import median
from lifecycle import ROLES, read


def register(bank_path, settings_path, out):
    from lifecycle import validate
    bank = read(bank_path)
    validate(bank)
    settings = read(settings_path)
    for key in ("revision", "image", "model", "harness", "tokenBudget", "tools", "reviewer"):
        if not settings.get(key):
            raise ValueError(f"Register {key} before dispatch")
    out.mkdir(mode=0o700)
    pairs = []
    order = []
    for _ in range(3):
        slots = [secrets.token_hex(8) for _ in range(2)]
        order.extend(slots)
        secrets.SystemRandom().shuffle(slots)
        pairs.append(dict(zip(("native", "seikika"), slots)))
    bank_hash = hashlib.sha256((json.dumps(bank, indent=2, ensure_ascii=False) + "\n").encode()).hexdigest()
    frozen = {"pairs": pairs, "order": order, "bankHash": bank_hash, "settings": settings}
    encoded = json.dumps(frozen, sort_keys=True).encode()
    (out / "allocation.json").write_bytes(encoded)
    print(hashlib.sha256(encoded).hexdigest())


def compare(registration, directory):
    allocation = registration["pairs"]
    slots = [s for pair in allocation for s in pair.values()]
    if (len(allocation) != 3 or any(set(p) != {"native", "seikika"} for p in allocation)
            or len(set(slots)) != 6 or any(Path(s).name != s or not s for s in slots)):
        raise ValueError("Expected three pairs with six unique slot IDs")
    totals = {"native": 0, "seikika": 0}
    banks = set()
    pairs = []
    for pair in allocation:
        results = {}
        for arm, slot in pair.items():
            path = directory / (slot + ".json")
            if not path.exists():
                results[arm] = {"slot": slot, "success": False, "missingReport": True}
                continue
            r = read(path)
            if (r["bankHash"] != registration["bankHash"] or r["slot"] != slot or r["arm"] != arm):
                raise ValueError(f"Report identity or case bank mismatch in slot {slot}")
            banks.add(r["bankHash"])
            success = r["primarySuccess"]
            if type(success) is not bool:
                raise ValueError("Invalid primary outcome")
            totals[arm] += int(success)
            results[arm] = dict(slot=slot, success=success, agreement=r["agreement"],
                                diagnostics=r["diagnostics"], review=r["findings"],
                                errors=sum(not row["correct"] for row in r["cases"]),
                                stages=r["stages"])
        pairs.append(results)
    if len(banks) > 1:
        raise ValueError("Case banks differ across slots")
    effort = {}
    for arm in totals:
        effort[arm] = {}
        for role in ROLES:
            seconds = [s["seconds"] for pair in pairs if (s := pair[arm].get("stages", {}).get(role, {}))
                       and "seconds" in s]
            effort[arm][role] = {"observed": len(seconds), "medianSeconds": median(seconds) if seconds else None}
    return {"teamsPerArm": 3, "successes": totals, "barMet": totals["seikika"] >= 2
            and totals["seikika"] - totals["native"] >= 2, "pairs": pairs, "effort": effort}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    command = parser.add_subparsers(dest="action", required=True)
    freeze = command.add_parser("register", help="freeze three private randomized pairs; print commitment")
    freeze.add_argument("bank", type=Path)
    freeze.add_argument("settings", type=Path)
    freeze.add_argument("output", type=Path)
    score = command.add_parser("score", help="count all six registered slots, including missing reports")
    score.add_argument("allocation", type=Path)
    score.add_argument("commitment", help="SHA-256 recorded before dispatch")
    score.add_argument("reports", type=Path)
    a = parser.parse_args()
    if a.action == "register":
        register(a.bank, a.settings, a.output)
    else:
        if hashlib.sha256(a.allocation.read_bytes()).hexdigest() != a.commitment:
            parser.error("Registration commitment changed")
        print(json.dumps(compare(read(a.allocation), a.reports), indent=2))
