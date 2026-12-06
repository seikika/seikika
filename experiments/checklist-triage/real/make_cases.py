#!/usr/bin/env python3
"""Build round 2's calibration cases from the owner's labels and the arms' runs, then copy the runs.

A case's expected verdict is the owner's label where labels.yaml gives one, else the verdict on
which the first S5, M5 and F5 runs agree. An item the owner skipped takes the adjudicators' label
where the two agree (adjudications/*.yaml, README addendum 3), and is otherwise left out of its case.
S1 is left out: it covers five subjects, for cost only. Fails if an item has no label and no
unanimous verdict. Run from the checkout root, then score:
seikika assess calibrate experiments/checklist-triage/real/portal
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


def adjudicated():
    """The label per (skill, criterion) on which every adjudicator agrees."""
    files = sorted((HERE / "adjudications").glob("*.yaml"))
    sets = [
        {
            (s, c): str(v).lower()
            for s, cs in yaml.safe_load(f.read_text())["labels"].items()
            for c, v in cs.items()
        }
        for f in files
    ]
    if len(sets) < 2:
        return {}
    return {
        k: v
        for k, v in sets[0].items()
        if v in VERDICTS and all(o.get(k) == v for o in sets[1:])
    }


def main():
    subjects = yaml.safe_load((HERE / "subjects.yaml").read_text())
    labels = yaml.safe_load((HERE / "labels.yaml").read_text())["labels"] or {}
    owner = {(s, c): v for s, cs in labels.items() for c, v in (cs or {}).items()}
    blank = sorted(k for k, v in owner.items() if v not in VERDICTS | {"skip"})
    if blank:
        sys.exit(
            f"labels.yaml: {len(blank)} item(s) unlabelled or not pass/fail/unsure/skip, e.g. {blank[0]}"
        )
    agreed = adjudicated()
    left_out = []
    arms = [answers(a) for a in LABELLERS]
    criteria = sorted({c for _, c in arms[0]})
    cases = HERE / "portal" / "cases"
    shutil.rmtree(cases, ignore_errors=True)
    (cases / "runs").mkdir(parents=True)
    for skill in subjects["subjects"]:
        expected = {}
        for c in criteria:
            given = {a.get((skill, c)) for a in arms}
            if owner.get((skill, c)) == "skip":
                if (skill, c) in agreed:
                    expected[c] = agreed[(skill, c)]
                else:
                    left_out.append(f"{skill}/{c}")
            elif (skill, c) in owner:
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
    if left_out:
        print(f"left out (skipped, adjudicators disagree): {', '.join(left_out)}")
    print(
        f"wrote {len(subjects['subjects'])} cases and {len(list((cases / 'runs').glob('*.yaml')))} runs"
    )


if __name__ == "__main__":
    main()
