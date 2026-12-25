"""Inventory repository practices without executing inspected commands."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import sys

import yaml

HERE = Path(__file__).resolve().parent
READER = runpy.run_path(str(HERE / "routes.py"))
REVIEW = READER["REVIEW"]


def load(path):
    return json.loads(path.read_bytes(), object_pairs_hook=REVIEW["unique"],
                      parse_constant=REVIEW["invalid_constant"])


def adoption(path):
    if not path:
        return {}
    split = REVIEW["projection"](load(path))
    if split is None:
        raise ValueError("unsupported adoption report, check policy and evidence")
    result = {}
    for key, (_, members) in split.items():
        result[key] = dict(total=len(members), passing=sum(not row for row in members.values()),
                           failures={name: list(sorted(row)) for name, row in members.items() if row})
        if key == "types":
            result[key]["passing"] = sum(not (set(row) - {"converted"}) for row in members.values())
            result[key]["converted"] = sum("converted" not in row for row in members.values())
    return result


def assessments(path):
    if not path:
        return {}
    data = load(path)
    if data["invalid"]:
        raise ValueError("invalid assessments")
    states = {}
    for row in data["rubrics"]["ci-adequacy"]:
        entity = row["entity"]
        if entity in states:
            raise ValueError("ambiguous assessment")
        # Saved reports are observations at capture time, never attestations
        # about the revision being inspected or the live branch protection.
        status = row["state"]
        if status == "fresh":
            status = ("failed" if "enforced" in row["failing"] else
                      "unsure" if "enforced" in row["unsure"] else "reported pass")
        states[entity] = status
    return states


def inventory(root, packs, hints=(), progress=None, reviews=None):
    routes = READER["trace"](root, packs, hints)
    unknown = [r for r in routes if r["status"] in ("unknown", "broken")]
    rows = []
    for practice in sorted(p["practice"] for p in packs.values() if p["kind"] == "practice"):
        found = [r for r in routes if r["check"] == practice]
        row = {"practice": practice}
        for caller in ("guide", "local", "ci"):
            row[caller] = sorted({(r["chain"] or ["direct"])[-1] for r in found if r["caller"] == caller})
        def terminals(role):
            return {(r["sources"][len(r["chain"]) - 1], r["chain"][-1])
                    for r in found if r["caller"] == role and r["chain"]}
        row["shared"] = sorted({key for _, key in terminals("ci") & terminals("guide")})
        row["enforcement"] = (reviews or {}).get("practice:" + practice, "unknown")
        row["adoption"] = (progress or {}).get(practice)
        questions = []
        if not row["guide"] and row["ci"]:
            questions.append("document the check for contributors")
        if row["guide"] and not row["ci"]:
            questions.append("trace CI coverage")
        if not row["local"]:
            questions.append("identify a local task")
        if row["ci"] and row["guide"] and not row["shared"]:
            questions.append("compare the two invocations")
        if any(r["caller"] == "ci" and r["context"] != "pr-declared, continue-on-error=default"
               for r in found):
            questions.append("inspect triggers and failure handling")
        if not found:
            questions.append("decide applicability")
        if row["enforcement"] != "reported pass":
            questions.append("verify runs and merge rules")
        row["review"] = questions
        rows.append(row)
    return dict(format="repo-inventory/v1", practices=rows, routes=routes, unresolved=len(unknown),
                limits={name: pack["limits"] for name, pack in packs.items()})


def table(data):
    def names(values):
        return ", ".join(values) or "?"

    print("Practice | Guide | Local | CI declaration | Enforcement snapshot | Adoption snapshot")
    for row in data["practices"]:
        base = row["adoption"]
        adopted = f"{base['passing']}/{base['total']}" if base and base["total"] else "?"
        print(" | ".join([row["practice"], names(row["guide"]), names(row["local"]), names(row["ci"]),
                          row["enforcement"], adopted]))
        if row["review"]:
            print("  Review — " + ", ".join(row["review"]))
    print(f"? means no confirmed evidence. {data['unresolved']} unresolved calls or delegations.")
    print("Use --json for paths and trigger conditions. Check snapshots against this revision.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, nargs="?", default=Path.cwd())
    parser.add_argument("--declarations", type=Path, default=HERE / "declarations")
    parser.add_argument("--bindings", type=Path, help="reviewed wrapper annotations")
    parser.add_argument("--baseline", type=Path, help="saved adoption report")
    parser.add_argument("--assessments", type=Path, help="saved adequacy assess check JSON")
    output = parser.add_mutually_exclusive_group()
    output.add_argument("--json", action="store_true")
    output.add_argument("--records", action="store_true", help="emit adoption.yaml practice NDJSON")
    args = parser.parse_args()
    root = args.root.resolve(strict=True)
    if not root.is_dir():
        raise ValueError("expected a checkout")
    packs = READER["declarations"](args.declarations)
    hints = load(args.bindings) if args.bindings else []
    data = inventory(root, packs, hints, adoption(args.baseline), assessments(args.assessments))
    data["inputs"] = {label: hashlib.sha256(path.read_bytes()).hexdigest()
                      for label, path in (("baseline", args.baseline), ("assessments", args.assessments),
                                          ("bindings", args.bindings)) if path}
    data["declarations"] = hashlib.sha256(json.dumps(packs, sort_keys=True).encode()).hexdigest()
    if args.records:
        for row in data["practices"]:
            name = row["practice"]
            fields = {key: [task for task in row[key] if task != "direct"] for key in ("ci", "local", "shared")}
            fields["agent"] = [task for task in row["guide"] if task != "direct"]
            fields["direct"] = sorted({r["location"] for r in data["routes"]
                                       if r["check"] == name and not r["chain"]})
            print(json.dumps(dict(type="record", kind="practice", externalId="practice:" + name,
                                  data=dict(practice=name, **fields))))
    elif args.json:
        print(json.dumps(data, indent=2, sort_keys=True))
    else:
        table(data)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, IndexError, TypeError, AttributeError, OSError, yaml.YAMLError) as exc:
        sys.exit(f"Inventory unavailable: {exc}")
