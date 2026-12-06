"""Build the swipe page the owner labels round 2's items on (README, addendum 3).

It embeds, for each item in labels.yaml: the criterion's text from brief.md, the skill's SKILL.md
and evals, every skill's description, and the adjudicators' labels and reasons from
adjudications/*.yaml, which the page shows only after the owner answers. Run from the checkout
root: python3 experiments/checklist-triage/real/label-page/build.py OUT.html
Then publish OUT.html as an artifact whose page declares a `db` (rules: owner reads and writes);
each answer is saved to `labels/<skill>__<criterion>` as {v, skill, criterion, at}.
"""

import json
import pathlib
import re
import sys

import yaml

HERE = pathlib.Path(__file__).resolve().parent
REAL = HERE.parent
SKILLS = pathlib.Path("plugins/seikika-operator/skills")
CRITERION = re.compile(
    r"### (\S+)\n\n\*\*Question\.\*\* (.*?)\n\n\*\*Guidance\.\*\* (.*?)\n\n"
    r"- Example \(pass\): (.*?)\n- Example \(fail\): (.*?)\n",
    re.S,
)
LABEL = re.compile(r"^    ([\w-]+):\s*(pass|fail|unsure)\b\s*(?:#\s*(.*))?$")
NAMES = {"A": "Reviewer A (frontier tier)", "B": "Reviewer B (mid tier)"}


def description(path):
    front = path.read_text().split("---")[1]
    return " ".join(str(yaml.safe_load(front).get("description", "")).split())


def reasons(path):
    """Labels and the reason comment after each, which YAML parsing would drop."""
    out, skill = {}, None
    for line in path.read_text().splitlines():
        if m := re.match(r"^  ([\w-]+):\s*$", line):
            skill = m[1]
            out[skill] = {}
        elif (m := LABEL.match(line)) and skill:
            out[skill][m[1]] = {"v": m[2], "r": (m[3] or "").strip()}
    return out


def main(out):
    labels = yaml.safe_load((REAL / "labels.yaml").read_text())["labels"]
    brief = (REAL / "brief.md").read_text()
    criteria = {
        m[1]: {"q": m[2], "g": m[3], "pass": m[4], "fail": m[5]}
        for m in CRITERION.finditer(brief)
    }
    skills = {}
    for skill in labels:
        evals = SKILLS / skill / "evals" / "evals.json"
        skills[skill] = {
            "body": (SKILLS / skill / "SKILL.md").read_text(),
            "evals": json.dumps(json.loads(evals.read_text()), indent=1)
            if evals.exists()
            else None,
        }
    data = {
        "items": [
            {"id": f"{s}__{c}", "skill": s, "criterion": c}
            for s, cs in labels.items()
            for c in cs
        ],
        "criteria": criteria,
        "skills": skills,
        "descriptions": {
            p.parent.name: description(p) for p in sorted(SKILLS.glob("*/SKILL.md"))
        },
    }
    reviewers = {
        NAMES.get(p.stem, p.stem): {"labels": reasons(p)}
        for p in sorted((REAL / "adjudications").glob("*.yaml"))
    }
    page = (HERE / "template.html").read_text()
    page = page.replace("/*DATA*/", json.dumps(data).replace("<", "\\u003c"))
    page = page.replace(
        "/*ADJ*/", json.dumps({"reviewers": reviewers}).replace("<", "\\u003c")
    )
    pathlib.Path(out).write_text(page)
    print(f"{out}: {len(data['items'])} items, {len(reviewers)} reviewers")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "label-page.html")
