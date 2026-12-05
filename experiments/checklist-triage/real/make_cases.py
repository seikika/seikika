#!/usr/bin/env python3
"""Build round 2's calibration cases from the owner's labels and the arms' runs, then copy the runs.

A case's expected verdict is the owner's label where labels.yaml gives one, else the verdict on
which the first S5, M5 and F5 runs agree. S1 is left out: it covers five subjects, for cost only. Fails if any verdict has neither. Run from the checkout
root, then score: seikika assess calibrate experiments/checklist-triage/real/portal
"""

import pathlib
import shutil
import sys

import yaml

HERE = pathlib.Path(__file__).resolve().parent
VERDICTS = {"pass", "fail", "unsure"}
LABELLERS = ("S5", "M5", "F5")


def answers(arm):
    """The verdict per (skill, criterion) in one arm's run file."""
    doc = yaml.safe_load((HERE / "runs" / f"{arm}.yaml").read_text())
    return {
        (s, c): str(v).lower()
        for s, cs in doc["answers"].items()
        for c, v in cs.items()
    }


def main():
    subjects = yaml.safe_load((HERE / "subjects.yaml").read_text())
    labels = yaml.safe_load((HERE / "labels.yaml").read_text())["labels"] or {}
    owner = {(s, c): v for s, cs in labels.items() for c, v in (cs or {}).items()}
    blank = sorted(k for k, v in owner.items() if v not in VERDICTS)
    if blank:
        sys.exit(
            f"labels.yaml: {len(blank)} item(s) unlabelled or not pass/fail/unsure, e.g. {blank[0]}"
        )
    arms = [answers(a) for a in LABELLERS]
    criteria = sorted({c for _, c in arms[0]})
    cases = HERE / "portal" / "cases"
    shutil.rmtree(cases, ignore_errors=True)
    (cases / "runs").mkdir(parents=True)
    for skill in subjects["subjects"]:
        expected = {}
        for c in criteria:
            given = {a.get((skill, c)) for a in arms}
            if (skill, c) in owner:
                expected[c] = owner[(skill, c)]
            elif len(given) == 1 and given <= VERDICTS:
                expected[c] = given.pop()
            else:
                sys.exit(f"{skill}/{c}: the arms disagree and labels.yaml has no label")
        case = {
            "description": f"The skill {skill} at commit {subjects['commit']}, read from the repository as brief.md says.",
            "facts": {
                "skill": f"plugins/seikika-operator/skills/{skill}",
                "commit": subjects["commit"],
            },
            "expected": expected,
        }
        (cases / f"{skill}.yaml").write_text(yaml.safe_dump(case, sort_keys=False))
    # S1 covers five subjects, for cost only: calibrate would set it aside as unanswered.
    for run in sorted(
        r for r in (HERE / "runs").glob("*.yaml") if not r.name.startswith("S1")
    ):
        shutil.copy(run, cases / "runs" / run.name)
    print(
        f"wrote {len(subjects['subjects'])} cases and {len(list((cases / 'runs').glob('*.yaml')))} runs"
    )


if __name__ == "__main__":
    main()
