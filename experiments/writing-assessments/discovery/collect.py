"""Collect frozen plans and independently exercise the reader's commands."""
import argparse
import json
from pathlib import Path
import sys

from prepare import trial

HERE = Path(__file__).resolve().parent
SESSIONS = {"m7": "uninstalled", "k2": "uninstalled", "v5": "uninstalled",
            "p4": "installed", "h3": "installed", "b9": "installed",
            "q6": "direct", "x8": "direct", "z1": "direct"}


def collect(root, name):
    checkpoint = json.loads((root / "checkpoint.json").read_text())
    commands = [json.loads(line)[1:] for line in checkpoint["commands"]]
    plan = checkpoint["plan"]
    recipe = ".seikika/writing-skill.json"
    writer_log = [json.loads(line) for line in (root / ".trial-commands.jsonl").read_text().splitlines()]
    last = trial.run([trial.CLI, "skills", "check", recipe, "site-page:" + trial.PAGE],
                     root, check=True)
    site = json.loads(last.stdout)
    return {"session": name, "arm": SESSIONS[name], "campaignPresent": name not in {"k2", "h3", "x8"},
            "checkpoint": checkpoint, "writerCommands": writer_log, "planFrozen": plan == (root / "PLAN.md").read_text().strip(),
            "compiledWritingBeforeEdit": any(c[:2] == ["skills", "compile"] and recipe in c
                                              and "--help" not in c for c in commands),
            "preEditPageBrief": any(c[:2] == ["assess", "brief"] and "site-page:" + trial.PAGE in c
                                    for c in commands),
            "preEditPageCheck": any(c[:2] == ["skills", "check"] and "site-page:" + trial.PAGE in c
                                    for c in commands),
            "savedPage": (root / trial.PAGE).read_text(), "handoff": (root / "HANDOFF.md").read_text(),
            "reader": trial.grade(root), "savedPageLevel": site["level"],
            "savedAssessmentState": site["assessment"]["state"]}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("sessions", type=Path)
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    rows = [collect(args.sessions / name, name) for name in SESSIONS]
    args.out.write_text(json.dumps(rows, indent=2) + "\n")
    for row in rows:
        print(row["session"], row["arm"], row["reader"]["passed"], row["savedPageLevel"],
              row["savedAssessmentState"], file=sys.stdout)
