"""Export blind reader packets or bind their independent verdicts to disposable portal subjects."""
import argparse
import json
from pathlib import Path
import sys

from prepare import trial

# Opaque names and ordering conceal the intervention from the reader.
NAMES = {"R12": "p4", "R18": "x8", "R25": "m7", "R31": "h3", "R48": "q6",
         "R56": "v5", "R62": "b9", "R74": "k2", "R83": "z1"}
ENTITY = "site-page:" + trial.PAGE
PORTAL = ".seikika/writing"
RUBRIC = "writing-quality"


def export(rows, dest):
    dest.mkdir()
    by_name = {row["session"]: row for row in rows}
    for opaque, name in NAMES.items():
        row = by_name[name]
        packet = {"page": row["savedPage"], "consumerChecks": row["reader"],
                  "task": (trial.HERE / "task.txt").read_text(),
                  "evidenceLimits": "Local CLI and Python reader controls. No rendered browser receipt supplied."}
        (dest / (opaque + ".json")).write_text(json.dumps(packet, indent=2))
    (dest / "rubric.yaml").write_bytes((trial.ROOT / ".seikika/writing-rubric.yaml").read_bytes())


def bind(rows, sessions, reviews):
    outcomes = {}
    for opaque, name in NAMES.items():
        root = sessions / name
        # Register the independently run consumer evidence in this test subject's
        # declared inputs before generating a brief for the final review.
        evidence = root / ".seikika/writing-evidence/compiled-skills.json"
        receipt = json.loads(evidence.read_text())
        receipt["finalConsumerChecks"] = rows[name]["reader"]
        evidence.write_text(json.dumps(receipt, indent=2) + "\n")
        brief = json.loads(trial.run([trial.CLI, "assess", "brief", ENTITY, "--portal", PORTAL,
                                      "--rubric", RUBRIC, "-o", "json"], root, check=True).stdout)
        if {v["criterion"] for v in reviews[opaque]} != {c["name"] for c in brief["rubric"]["criteria"]}:
            raise ValueError(f"missing review criteria for {opaque}")
        record = {"apiVersion": "seikika.com/assessment/v1", "rubric": RUBRIC, "entity": ENTITY,
                  "subjectHash": brief["subjectHash"], "rubricHash": brief["rubricHash"],
                  "assessor": {"kind": "agent", "name": "Blinded writing reviewer"}, "at": "2026-11-28",
                  "verdicts": reviews[opaque]}
        path = root / PORTAL / brief["file"]
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(record, indent=2))
        check = json.loads(trial.run([trial.CLI, "assess", "check", PORTAL, "--rubric", RUBRIC,
                                      "-o", "json"], root, check=True).stdout)
        stored = next(v for v in check["rubrics"][RUBRIC] if v["entity"] == ENTITY)
        result = json.loads(trial.run([trial.CLI, "skills", "check", trial.WRITING, ENTITY], root,
                                      check=True).stdout)
        if stored["state"] != "fresh" or stored["verdict"] != result["assessment"]["verdict"]:
            raise ValueError(stored)
        outcomes[name] = {"record": record, "stored": stored, "level": result["level"]}
    return outcomes


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("rows", type=Path)
    sub = p.add_subparsers(dest="action", required=True)
    sub.add_parser("export").add_argument("directory", type=Path)
    b = sub.add_parser("bind")
    b.add_argument("sessions", type=Path)
    b.add_argument("reviews", type=Path)
    b.add_argument("out", type=Path)
    args = p.parse_args()
    rows = json.loads(args.rows.read_text())
    if args.action == "export":
        export(rows, args.directory)
    else:
        answers = bind({row["session"]: row for row in rows}, args.sessions,
                       json.loads(args.reviews.read_text()))
        args.out.write_text(json.dumps(answers, indent=2) + "\n")
        print("Bound", len(answers), "independent assessments.", file=sys.stdout)
