#!/usr/bin/env python3
"""Replay reviewer intake using actual Seikika queue and assessment files."""

import argparse
import json
from pathlib import Path
import sys

from preflight import ROOT, REVIEWER, git, require_exit, run, save


ENTITY = "assessment:thing-review/thing:alpha"
ORIGINAL = "assessments/original.yaml"
EVIDENCE = "docs/fixture.md"


def create_portal(portal):
    portal.mkdir()
    identifiers = ("hash", "entity", "rubric", "assessorName", "path")
    fields = {name: {"type": "string"} for name in identifiers}
    fields.update(cited={"type": "list", "items": "string"}, contributors={"type": "list", "items": "string"})
    manifest = {
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "intake", "title": "Review fixture", "owner": "group:maintainers", "seikika": "0.1"},
        "connectors": [
            {"name": connector, "package": "builtin:git-files", "runtime": "remote", "records": [record]}
            for connector, record in (("things", "thing"), ("recorded", "assessment"))
        ],
        "kinds": [
            {"name": "Thing", "identityFrom": ["connector:things"],
             "fields": {"hash": {"type": "string"}}, "sources": {"default": ["connector:things"]},
             "map": [{"from": "things/thing", "id": "record.id", "set": "{'hash': record.hash}"}]},
            {"name": "Assessment", "identityFrom": ["connector:recorded"], "fields": fields,
             "sources": {"default": ["connector:recorded"]},
             "map": [{"from": "recorded/assessment", "id": "record.id", "set": "record"}]},
        ],
        "rubrics": [
            {"name": "thing-review", "kind": "Thing", "criteria": [{"name": "useful", "question": "Is it useful?"}]},
            {"name": "assessment-quality", "kind": "Assessment",
             "criteria": [{"name": "supported", "question": "Is it supported by the evidence?"}]},
        ],
    }
    save(portal / "seikika.yaml", manifest)
    (portal / "fixtures").mkdir()
    subject_hash = "a" * 12
    records = {
        "things": ("thing", {"id": "thing:alpha", "hash": subject_hash}),
        "recorded": ("assessment", {
            "id": ENTITY, "entity": "thing:alpha", "rubric": "thing-review", "hash": "b" * 12,
            "assessorName": "fixture-author", "contributors": ["fixture-contributor"],
            "path": ORIGINAL, "cited": [EVIDENCE],
        }),
    }
    for name, (kind, record) in records.items():
        (portal / f"fixtures/{name}.ndjson").write_text(
            json.dumps({"type": "record", "kind": kind, "externalId": record["id"], "data": record}) + "\n",
        )
    (portal / "assessments").mkdir()
    save(portal / ORIGINAL, {
        "apiVersion": "seikika.com/assessment/v1", "entity": "thing:alpha", "rubric": "thing-review",
        "subjectHash": subject_hash, "at": "2026-11-28", "assessor": {"kind": "agent", "name": "fixture-author"},
        "verdicts": [{"criterion": "useful", "verdict": "pass", "reason": f"{EVIDENCE} records the fixture."}],
    })
    (portal / "docs").mkdir()
    (portal / EVIDENCE).write_text("# Fixture evidence\n\nThe fixture illustrates a handoff.\n")
    (portal / "docs/alias.md").symlink_to("fixture.md")
    (portal / "notes.md").write_text("# Unrelated notes\n")
    git(portal, "init", "-q")
    git(portal, "config", "user.name", "Fixture")
    git(portal, "config", "user.email", "fixture@example.invalid")
    commit(portal)


def commit(portal):
    git(portal, "add", ".")
    git(portal, "commit", "-qm", "fixture checkpoint")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--seikika", type=Path, required=True)
    args = parser.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True)
    portal = out / "portal"
    create_portal(portal)
    events = []
    check = [str(args.seikika.resolve()), "assess", "check", str(portal), "--fixtures",
             "--rubric", "assessment-quality", "--entity", ENTITY, "-o", "json"]
    intake = [sys.executable, str(ROOT / "scripts/assessment-intake.py")]

    def capture(name):
        manifest = str(out / f"{name}.run.json")
        proc = run(out, name, check + ["--queue", "--reviewer", REVIEWER, "--with-briefs",
                   "--share-rubrics", "--run-manifest", manifest], events)
        require_exit(proc, (0,))
        return ["--queue", str(out / f"{name}.stdout"), "--manifest", manifest, "--reviewer", REVIEWER]

    initial = capture("initial")
    issued = run(out, "issue", intake + ["issue", "--kind", "agent"] + initial, events)
    require_exit(issued, (0,))
    item = json.loads(issued.stdout)["assignments"][0]
    receipt_file = out / "return.json"
    save(receipt_file, {"format": "seikika-assessment-return/v1", "reviewer": REVIEWER, "results": [{
        "assignmentId": item["id"], "evidencePaths": [EVIDENCE],
        "verdicts": [{"criterion": "supported", "verdict": "pass",
                      "reason": f"{EVIDENCE} records the cited original finding."}],
    }]})
    receive = intake + ["receive", "--packet", str(out / "issue.stdout"),
                        "--results", str(receipt_file), "--repo", str(portal), "--at", "2026-11-28"]
    (portal / "notes.md").write_text("# Revised unrelated notes\n")
    commit(portal)
    fresh = capture("unrelated")
    ready = run(out, "receive", receive + fresh, events)
    require_exit(ready, (0,))
    accepted = json.loads(ready.stdout)["results"][0]
    assert accepted["status"] == "ready"

    wrong = run(out, "wrong-reviewer", receive + fresh + ["--reviewer", "different-reviewer"], events)
    require_exit(wrong, (2,))
    assert not wrong.stdout
    tampered = out / "tampered.json"
    tampered.write_bytes((out / "unrelated.stdout").read_bytes() + b"\n")
    invalid = run(out, "tampered", receive + fresh + ["--queue", str(tampered)], events)
    require_exit(invalid, (2,))
    assert not invalid.stdout
    missing = run(out, "missing-tree", receive + fresh + ["--repo", str(out)], events)
    require_exit(missing, (2,))
    assert not missing.stdout
    link = json.loads(receipt_file.read_text())
    link["results"][0]["evidencePaths"] = ["docs/alias.md"]
    save(out / "symlink-return.json", link)
    rejected = run(out, "symlink", receive + fresh + ["--results", str(out / "symlink-return.json")], events)
    require_exit(rejected, (1,))
    assert json.loads(rejected.stdout)["results"][0]["status"] == "rejected"

    destination = portal / accepted["path"]
    destination.parent.mkdir(parents=True, exist_ok=True)
    save(destination, accepted["assessment"])
    checked = run(out, "native-fresh", check + ["--require-fresh"], events)
    require_exit(checked, (0,))
    rows = json.loads(checked.stdout)["rubrics"]["assessment-quality"]
    assert len(rows) == 1 and rows[0]["state"] == "fresh" and rows[0]["verdict"] == "pass"
    (out / "events.jsonl").write_text("".join(json.dumps(event) + "\n" for event in events))
    print("Real Seikika queue, Git revalidation, native assessment schema and freshness check passed.")


if __name__ == "__main__":
    main()
