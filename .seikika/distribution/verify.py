"""Run the Pages distribution gate from a built checkout."""

import json
import subprocess
import sys

from collect import ROOT, subjects

PORTAL = ".seikika/distribution"
CARD = "distribution-discovery"


def check(report, expected):
    if report["fixtures"] or report["skippedConnectors"]:
        raise ValueError("Expected a live distribution scan without skips")
    scores = report["results"][CARD]
    if not expected or scores.keys() != expected:
        raise ValueError(f"Distribution roster mismatch: {expected ^ scores.keys()}")
    return [key for key, value in scores.items() if value["level"] != "gold"]


if __name__ == "__main__":
    subprocess.run([sys.executable, "-B", PORTAL + "/test_collect.py"], cwd=ROOT, check=True)
    subprocess.run(["seikika", "test", PORTAL], cwd=ROOT, check=True)
    items, _ = subjects()
    expected = {"artifact:" + item.name for item in items}
    command = ["seikika", "report", PORTAL]
    report = json.loads(subprocess.check_output([*command, "-o", "json"], cwd=ROOT))
    failures = check(report, expected)
    if failures:
        subprocess.run(command, cwd=ROOT, check=True)
        sys.exit("Below gold: " + ", ".join(failures))
    print(f"{CARD}: {len(expected)} of {len(expected)} gold")
