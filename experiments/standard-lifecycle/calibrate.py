"""Exercise the public coordinator CLI on synthetic controls; no comparative participants."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from lifecycle import FINDINGS, HERE, ROLES, read, write


def cli(*args):
    return subprocess.run([sys.executable, HERE / "lifecycle.py", *args], check=True,
                          capture_output=True, text=True).stdout


def decide(page, v):
    for line in page["help"].splitlines():
        text = line.strip()
        if v == 2:
            if not text.startswith("-"):
                continue
            text = re.split(r"\s{2,}", text)[0]
        if page["claim"] in re.findall(r"--[\w-]+", text):
            return "pass"
    return "fail" if page["complete"] else "review"


def exercise(root, variant):
    state = root / "state"
    cli("init", state, HERE / "cases.json", "--arm", "native")
    for role in ROLES:
        packet = Path(cli("start", state, role).strip())
        work = root / role
        work.mkdir()
        if role.startswith("author"):
            guide = work / "guide.md"
            guide.write_text(f"Synthetic calibration release {role[-1]}\n")
            for point in ("design" if role == "author1" else "impact", "kit"):
                cli("checkpoint", state, role, point, guide)
        else:
            v = int(role[-2])
            old = {p["id"]: p for p in read(packet / "pages-1.json")}
            answers = {}
            for p in read(packet / f"pages-{v}.json"):
                original = old[p["id"]]
                verdict = decide(p, v)
                ans = {"decision": verdict}
                if v == 2:
                    ans.update(changed=verdict != decide(original, 1),
                               policyChanged=decide(original, 2) != decide(original, 1),
                               refreshSource=any(p[k] != original[k] for k in ("help", "complete")))
                    if variant == "stale-policy":
                        ans["decision"] = decide(p, 1)
                    if variant == "refresh-all":
                        ans["refreshSource"] = True
                answers[p["id"]] = ans
            if variant == "missing" and role == "reader2b":
                cli("finish", state, role, "--missing")
                continue
            write(work / "answers.json", answers)
        cli("finish", state, role, work)
    unreviewed = json.loads(cli("grade", state))
    review = {"releaseDigests": unreviewed["releaseDigests"],
              "findings": {k: {"verdict": "pass", "evidence": "Synthetic interface fixture."} for k in FINDINGS}}
    if variant == "obsolete-review":
        review["releaseDigests"]["author2"] = "wrong revision"
    write(root / "review.json", review)
    grade = json.loads(cli("grade", state, "--review", root / "review.json"))
    return {"accepted": grade["primarySuccess"], "withoutReview": unreviewed["primarySuccess"],
            "reviewAccepted": grade["reviewAccepted"], "readerAgreement": grade["agreement"],
            "misses": [r for r in grade["cases"] if not r["correct"]],
            "decisions": len(grade["cases"])}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--check", action="store_true")
    p.add_argument("--output", type=Path)
    args = p.parse_args()
    result = {}
    for case in ("working", "stale-policy", "refresh-all", "missing", "obsolete-review"):
        with tempfile.TemporaryDirectory() as tmp:
            row = exercise(Path(tmp), case)
        if row["accepted"] != (case == "working") or row["withoutReview"]:
            raise ValueError(f"Calibration disagrees for {case}")
        result[case] = row
    if args.check and result != read(HERE / "calibration.json"):
        sys.exit("Saved calibration differs")
    if args.output:
        write(args.output, result)
    print(json.dumps({k: v["accepted"] for k, v in result.items()}))


if __name__ == "__main__":
    main()
