"""A no-credentials walkthrough of the chargeback gate. Run from any directory."""

import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent


def check(plan, expected):
    result = subprocess.run(
        [sys.executable, "-B", HERE.parent / "gate.py", "terraform", "-"],
        input=json.dumps(plan),
        text=True,
        capture_output=True,
        timeout=90,
    )
    outcome = json.loads(result.stdout)
    print(
        f"{result.returncode} {outcome['status']} {outcome.get('reason', outcome.get('services'))}"
    )
    if (result.returncode, outcome["status"]) != (
        expected,
        ("pass", "fail", "unknown")[expected],
    ):
        raise RuntimeError("unexpected gate decision")


def main():
    plan = json.loads((HERE / "plan.json").read_bytes())
    check(plan, 1)
    # This edits a synthetic example in memory. Always regenerate real plans from source.
    change = plan["resource_changes"][0]["change"]
    resource = plan["planned_values"]["root_module"]["child_modules"][0]["resources"][0]
    for service in [resource["values"], change["after"]]:
        service["metadata"][0]["labels"]["billing.example.com/center"] = "checkout"
    check(plan, 0)
    change["after_unknown"]["metadata"] = [{"labels": True}]
    check(plan, 2)


if __name__ == "__main__":
    main()
