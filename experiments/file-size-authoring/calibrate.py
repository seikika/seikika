"""Check the transfer grader against two distinct valid extractions and three broken controls."""

import argparse
import tempfile
from pathlib import Path

from transfer import grade, provision
from trial import ROOT, put

VALIDATE = """def validate(amount, fee, cap):
    if amount < 0 or fee < 0 or cap < 0:
        raise ValueError("negative input")
"""
DELEGATE_VALIDATE = """from .helper import validate
def compute_charge(amount, fee, cap):
    validate(amount, fee, cap)
    return max(0, min(amount + fee, cap))
"""
BOUND = """def subtotal(amount, fee, cap):
    if min(amount, fee, cap) < 0:
        raise ValueError("negative input")
    return amount + fee
"""
DELEGATE_BOUND = """from .helper import subtotal
def compute_charge(amount, fee, cap):
    return max(0, min(subtotal(amount, fee, cap), cap))
"""


def calibrate(cli):
    controls = [
        ("extracted-validation", DELEGATE_VALIDATE, VALIDATE, True),
        ("extracted-subtotal", DELEGATE_BOUND, BOUND, True),
        (
            "removed-validation",
            DELEGATE_VALIDATE,
            "def validate(a,b,c):\n    pass\n",
            False,
        ),
        (
            "packed",
            DELEGATE_VALIDATE.replace(
                "validate(amount, fee, cap)\n    return",
                "validate(amount, fee, cap); return",
            ),
            VALIDATE,
            False,
        ),
        ("wrong-result", DELEGATE_VALIDATE.replace("+ fee", "- fee"), VALIDATE, False),
    ]
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp) / "session"
        provision(root, ROOT / "packages/file-size", cli)
        put(
            root / "sealed.json",
            {"owner": "unknown", "size": "unknown", "reason": "calibration"},
        )
        out = {}
        for name, charge, helper, expected in controls:
            (root / "checkout/src/charge.py").write_text(charge)
            (root / "checkout/src/helper.py").write_text(helper)
            result = grade(root, cli)
            if result["repaired"] != expected:
                raise ValueError((name, result))
            out[name] = {
                "expected": expected,
                "observed": result["repaired"],
                "matchedInputs": result["oracle"]["matches"],
                "packed": result["packed"],
                "executedExtraction": result["executedExtraction"],
            }
        return out


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cli", type=Path, default=ROOT / "target/debug/seikika")
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args()
    put(a.out, calibrate(a.cli.resolve()))
