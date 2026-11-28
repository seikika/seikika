#!/usr/bin/env python3
"""Export the assignable rows from a Seikika assessment handoff queue."""

import argparse
import csv
import json
import sys
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("queue", type=Path, help="untruncated --action hand-off-review JSON")
    parser.add_argument("--entities", action="store_true", help="write an --entity-file list")
    args = parser.parse_args()

    action = "hand-off-review"
    queue = json.loads(args.queue.read_text(encoding="utf-8"))
    if queue["scope"]["action"] != action or queue["invalid"]:
        parser.error("supply a valid assessment check filtered to hand-off-review")
    rows = queue["queue"]
    if len(rows) != queue["pendingByAction"].get(action, 0):
        parser.error("the handoff queue was truncated; rerun assess check with a larger limit")
    if len({row["entity"] for row in rows}) != len(rows):
        parser.error("the handoff queue contains duplicate assessment IDs")
    for row in rows:
        if row["action"] != action or "brief" in row or "primaryBrief" in row:
            parser.error("expected handoff metadata without briefs")

    if args.entities:
        for row in rows:
            print(row["entity"])
        return

    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow([
        "assessment", "assessed_entity", "original_path", "review_path",
        "subject_hash", "rubric_hash", "original_participants",
    ])
    for row in rows:
        participants = [row.get("originalAssessor"), *row.get("originalContributors", [])]
        writer.writerow([
            row["entity"], row["assessedEntity"], row["subjectPath"], row["assessmentPath"],
            row["versions"]["subject"]["current"], row["versions"]["rubric"]["current"],
            json.dumps([name for name in participants if name], ensure_ascii=False),
        ])


if __name__ == "__main__":
    main()
