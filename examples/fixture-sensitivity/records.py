"""Convert observed rule changes from the offline mutation experiment to records."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile


def record(edit):
    target = "/".join(edit[k] for k in ("card", "rule", "op"))
    data = {"target": target, "witness": "", "error": "", "rejection": ""}
    for suite in edit["sets"]:
        if not suite["flips"]:
            continue
        label = suite["set"] or "(default)"
        witness = f"{label} / {suite['flips'][0]}"
        if not data["witness"]:
            data["witness"] = witness
        for status, path, name, message in suite["failures"]:
            key = {"error": "error", "false": "rejection"}[status]
            data["witness"] = witness
            data[key] = f"{label} / {path} / {name} / {message}"
            if key == "rejection":
                break
        if data["rejection"]:
            break
    return {
        "type": "record",
        "kind": "mutation",
        "externalId": f"mutation:{target}",
        "data": data,
    }


def run(portal):
    with tempfile.TemporaryDirectory() as tmp:
        (Path(tmp) / ".seikika").symlink_to(portal.resolve(strict=True))
        rows = subprocess.check_output(["adoption_mutations"], cwd=tmp, text=True)
    if not rows.strip():
        raise SystemExit("No rule mutations produced")
    for line in rows.splitlines():
        print(json.dumps(record(json.loads(line))))


if __name__ == "__main__":
    run(Path(sys.argv[1]))
