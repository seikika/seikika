"""Convert observed rule changes from the offline mutation experiment to records."""

import argparse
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
    return [record(json.loads(line)) for line in rows.splitlines()]


def require_gold(records):
    """Score a completed replay outside the runner timeout, in an isolated consumer."""
    ids = {row["externalId"] for row in records}
    if not ids or len(ids) != len(records):
        raise SystemExit("Expected nonempty, unique mutation records")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "package").symlink_to(Path(__file__).resolve().parent)
        (root / "fixtures").mkdir()
        (root / "fixtures/mutations.ndjson").write_text(
            "".join(json.dumps(row) + "\n" for row in records)
        )
        manifest = {
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "audit", "owner": "group:maintainers", "seikika": "0.1"},
            "include": [
                {
                    "package": "package",
                    "with": {"evidenceCommand": ["cat", "fixtures/mutations.ndjson"]},
                }
            ],
        }
        (root / "seikika.yaml").write_text(json.dumps(manifest))
        report = json.loads(
            subprocess.check_output(
                ["seikika", "report", ".", "--fixtures", "-o", "json"], cwd=root
            )
        )
    scores = report["scores"]["fixture-sensitivity"]
    if set(scores) != ids:
        raise SystemExit("Scored inventory differs from replay")
    gaps = {key: row for key, row in scores.items() if row["level"] != "gold"}
    for key, row in gaps.items():
        print(key, row["level"], json.dumps(row.get("evidence", {})), file=sys.stderr)
    if gaps:
        raise SystemExit(f"{len(gaps)} of {len(ids)} mutations below gold")
    print(f"Gold mutations: {len(ids)} of {len(ids)}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("portal", type=Path)
    parser.add_argument(
        "--check", action="store_true", help="Require explicit rejection of every edit"
    )
    args = parser.parse_args()
    records = run(args.portal)
    if args.check:
        require_gold(records)
    else:
        for row in records:
            print(json.dumps(row))
