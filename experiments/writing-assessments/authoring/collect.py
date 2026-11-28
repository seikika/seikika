"""Collect prespecified reader outcomes, writer handoffs, timing, and observed tool use."""
import argparse
import json
from pathlib import Path
from statistics import median

from trial import ARMS, CLI, PAGE, WRITING, grade, run


def collect(folder, timing):
    results = []
    for tag, arm in ARMS.items():
        root = folder / tag
        result = grade(root)
        cmd = [CLI, "skills", "check", WRITING, "site-page:" + PAGE]
        score = run(cmd, root)
        cli_log = root / ".trial-commands.jsonl"
        invocations = [json.loads(line) for line in cli_log.read_text().splitlines()] if cli_log.exists() else []
        changed = run(["git", "diff", "--name-only", "HEAD"], root, check=True).stdout.splitlines()
        item = dict(session=tag, arm=arm, reader=result, trackedChanges=changed,
                    startingReview=(json.loads((root / "incoming-review.json").read_text())
                                    if arm == "skill" else None),
                    seconds=timing.get(tag), tokens=None,
                    directCliSpanSeconds=round(invocations[-1][0]-invocations[0][0],3)
                    if len(invocations)>1 else None,
                    structural=json.loads(score.stdout) if score.stdout.strip().startswith("{") else None,
                    scopedCLI=any(x[1:3] == ["skills", "check"] for x in invocations),
                    invocations=invocations, page=(root / PAGE).read_text(),
                    handoff=(root / "HANDOFF.md").read_text())
        results.append(item)
    summary = {}
    for arm in set(ARMS.values()):
        rows = [r for r in results if r["arm"] == arm]
        seconds = [r["seconds"] for r in rows if r["seconds"] is not None]
        summary[arm] = dict(sessions=len(rows), passes=sum(r["reader"]["passed"] for r in rows),
                            seconds=dict(min=min(seconds), median=median(seconds), max=max(seconds))
                            if seconds else None)
    return {"summary": summary, "sessions": results}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("timing", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    receipt = collect(args.folder, json.loads(args.timing.read_text()))
    args.output.write_text(json.dumps(receipt, indent=2) + "\n")
    print(json.dumps(receipt["summary"], indent=2))
