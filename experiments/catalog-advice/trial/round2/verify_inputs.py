"""Read-only replay of historical evidence against the final collector schema."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path

TRIAL = Path(__file__).resolve().parents[1]


def verify_case(project, repo, cli, case):
    result = project(repo, cli, case)
    template = result["candidate"]
    # The frozen packets predate portal-wide candidate-name and provenance fields.
    # Project precisely those template fields actually delivered to participants.
    candidate = {k: template[k] for k in ["name", "version", "source", "description"]}
    for collection, names in [("scorecards", "rules"), ("rubrics", "criteria")]:
        candidate[collection] = [
            {"name": item["name"], "source": item["templateSource"], names: item[names]}
            for item in template[collection]
        ]
    result["candidate"] = candidate
    rebuilt = (json.dumps(result, ensure_ascii=False, indent=2) + "\n").encode()
    original = (TRIAL / "cases" / (case + ".json")).read_bytes()
    if rebuilt != original:
        raise SystemExit(f"Case {case} differs from the frozen packet.")
    print(case, hashlib.sha256(rebuilt).hexdigest())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("intact", "removed", "cli"):
        parser.add_argument(name, type=lambda arg: Path(arg).resolve())
    args = parser.parse_args()
    spec = importlib.util.spec_from_file_location("frozen_driver", TRIAL / "packets.py")
    frozen = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(frozen)
    for c in frozen.CASES:
        verify_case(frozen.project, args.removed if c == "B" else args.intact, args.cli, c)


if __name__ == "__main__":
    main()
