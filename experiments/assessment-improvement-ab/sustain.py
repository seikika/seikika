#!/usr/bin/env python3
"""Replay a shared executable standard through successive fixture checkpoints."""

import argparse
import json
from pathlib import Path
import sys

from preflight import run, save


def record(fields):
    return {"type": "record", "kind": "check", "externalId": fields["id"], "data": fields}


def check(path):
    """The common probe and threshold used by both deterministic arms."""
    source = json.loads(path.read_text())
    for row in source["subjects"]:
        if row["id"] == source.get("omit"):
            continue
        fields = {"id": row["id"], "path": row["path"]}
        if row["observed"] is not None:
            fields["conformant"] = row["observed"] >= source["minimum"]
        print(json.dumps(record(fields)))


def reconcile_inventory(raw, expected):
    """Keep known subjects visible when the common probe omits a record."""
    rows = [json.loads(line) for line in raw.splitlines()]
    indexed = {row["externalId"]: row for row in rows}
    if len(indexed) != len(rows) or indexed.keys() - expected.keys():
        raise ValueError("probe returned duplicate or unexpected subjects")
    return "".join(json.dumps(indexed.get(key) or record({"id": key, "path": path})) + "\n"
                   for key, path in expected.items())


def portal(path, name):
    path.mkdir()
    (path / "fixtures").mkdir()
    save(path / "seikika.yaml", {
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": name, "title": "Standards replay", "owner": "group:maintainers", "seikika": "0.1"},
        "connectors": [{"name": "common-check", "package": "builtin:git-files",
                        "runtime": "remote", "records": ["check"]}],
        "kinds": [{
            "name": "Check", "identityFrom": ["connector:common-check"],
            "fields": {"conformant": {"type": "boolean"}, "path": {"type": "string"}},
            "sources": {"default": ["connector:common-check"]},
            "map": [{"from": "common-check/check", "id": "'check:' + record.id",
                     "set": "{'path': record.path, 'conformant': has(record.conformant) ? record.conformant : null}"}],
        }],
        "scorecards": [{
            "name": "minimum-evidence", "kind": "Check", "owner": "group:maintainers", "levels": ["bronze"],
            "ratchet": {"newEntitiesAtLeast": "bronze"},
            "rules": [{"name": "conforms", "level": "bronze", "check": "entity.conformant",
                       "evidence": "['evidence below the shared threshold']",
                       "fix": "Reproduce the reported check and repair the measured condition."}],
        }],
    })


def minimal(observations, baseline, update):
    records = [json.loads(line)["data"] for line in observations.read_text().splitlines()]
    current = {row["id"]: row.get("conformant") for row in records}
    previous = json.loads(baseline.read_text()) if baseline.exists() else current
    missing = {key for key, value in current.items() if value is None}
    regressions = {key for key, value in current.items() if value is False and previous.get(key) is not False}
    blocked = missing | regressions
    if update and not blocked:
        save(baseline, current)
    print(json.dumps({"blocked": sorted(blocked), "report": current}, sort_keys=True))
    return int(bool(blocked))


# Each checkpoint freezes an independent expected gate result.
# The only state promotions are explicitly reviewed baselines.
CASES = (
    ("initial-debt", "primary", {"alpha": 3, "beta": 1}, 2, True, False),
    ("unchanged-debt", "primary", {"alpha": 3, "beta": 1}, 2, False, False),
    ("repair", "primary", {"alpha": 3, "beta": 2}, 2, True, False),
    ("confirmed-repair", "primary", {"alpha": 3, "beta": 2}, 2, False, False),
    ("backslide", "primary", {"alpha": 3, "beta": 1}, 2, False, True),
    ("harmless-move", "primary", {"alpha": 3, "beta": 2}, 2, False, False),
    ("missing-evidence", "primary", {"alpha": 3, "beta": None}, 2, False, True),
    ("lost-observation", "primary", {"alpha": 3, "beta": None}, 2, False, True),
    ("new-failure", "primary", {"alpha": 3, "beta": 2, "gamma": 1}, 2, False, True),
    ("tightened-policy", "primary", {"alpha": 3, "beta": 2}, 3, False, True),
    ("transfer", "secondary", {"delta": 3}, 2, True, False),
    ("transferred-backslide", "secondary", {"delta": 1}, 2, False, True),
)


def replay(out, seikika):
    out.mkdir(parents=True)
    script = str(Path(__file__).resolve())
    shelves = {name: out / name for name in ("primary", "secondary")}
    for name, directory in shelves.items():
        portal(directory, name)
    results = []
    for name, shelf, values, threshold, update, blocked in CASES:
        path = out / name
        path.mkdir()
        events = []
        source = path / "checkpoint.json"
        directory = "moved" if name == "harmless-move" else "src"
        expected_paths = {key: f"{directory}/{key}.json" for key in values}
        save(source, {"minimum": threshold, "omit": "beta" if name == "lost-observation" else None, "subjects": [
            {"id": key, "observed": value, "path": expected_paths[key]}
            for key, value in values.items()
        ]})
        observed = run(path, "shared-check", [sys.executable, script, "check", str(source)], events)
        if observed.returncode:
            raise RuntimeError(f"shared probe failed at {name}: {observed.stderr.decode()}")
        site = shelves[shelf]
        observations = reconcile_inventory(observed.stdout, expected_paths)
        shared = path / "facts.ndjson"
        shared.write_text(observations)
        (site / "fixtures/common-check.ndjson").write_text(observations)
        promote = ["--update"] if update else []
        native = run(path, "minimal", [
            sys.executable, script, "minimal", str(shared),
            str(site / "minimal-baseline.json"), *promote,
        ], events)
        scored = run(path, "seikika", [
            str(seikika), "report", str(site), "--fixtures", "--fail-on-unknown",
            "--baseline", str(site / "seikika-baseline.json"),
            "--verdict", str(path / "seikika-verdict.json"), "-o", "json", *promote,
        ], events)
        expected_report = {key: None if value is None else value >= threshold for key, value in values.items()}
        states = {"pass": True, "fail": False, "unknown": None}
        seikika_report = {
            key.removeprefix("check:"): states[row["rules"]["conforms"]]
            for key, row in json.loads(scored.stdout)["scores"]["minimum-evidence"].items()
        }
        report_matches = json.loads(native.stdout)["report"] == expected_report == seikika_report
        decision = {"case": name, "expected": int(blocked), "minimal": native.returncode,
                    "seikika": scored.returncode, "reportMatches": report_matches}
        results.append(decision)
        (path / "events.jsonl").write_text("".join(json.dumps(event) + "\n" for event in events))
        print(f"{name}: expected {decision['expected']}, minimal {native.returncode}, "
              f"seikika {scored.returncode}, report matches {report_matches}")
    save(out / "summary.json", results)
    return int(any(not row["reportMatches"] or row["expected"] != row["minimal"]
                   or row["expected"] != row["seikika"] for row in results))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    run_args = commands.add_parser("replay")
    run_args.add_argument("--output", required=True, type=Path)
    run_args.add_argument("--seikika", required=True, type=Path)
    check_args = commands.add_parser("check")
    check_args.add_argument("snapshot", type=Path)
    plain = commands.add_parser("minimal")
    plain.add_argument("observations", type=Path)
    plain.add_argument("baseline", type=Path)
    plain.add_argument("--update", action="store_true")
    args = parser.parse_args()
    if args.command == "check":
        check(args.snapshot)
        return 0
    if args.command == "minimal":
        return minimal(args.observations, args.baseline, args.update)
    return replay(args.output.resolve(), args.seikika.resolve())


if __name__ == "__main__":
    sys.exit(main())
