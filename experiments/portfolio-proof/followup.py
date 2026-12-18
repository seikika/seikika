"""Diagnostic replay on exposed labels. Never overwrite the original blind study."""
import json
from pathlib import Path
import sys

from grade import HERE, SAMPLE, score


def observations(report):
    children = {child["key"]: child["report"] for child in report["children"]}
    if len(children) != len(report["children"]):
        raise ValueError("Duplicate repository")
    result = {}
    for item in SAMPLE:
        repo = item["repo"]
        leaf = children[repo.lower()]
        subject = f"project-language:gh-{item['id']}-{item['lang']}"
        fields = leaf["entities"][subject]["fields"]
        if fields["primary"] != repo or fields["revision"] != item["sha"]:
            raise ValueError("Wrong sample")
        row = result[repo] = dict(sha=fields["revision"])
        for practice in ("testing", "analysis"):
            decision = leaf["scores"]["language-"+practice][subject]
            row[practice] = "unknown" if decision["level"] == "skipped" else decision["rules"]["requirement"]
    return result


if __name__ == "__main__":
    observed = observations(json.loads(Path(sys.argv[1]).read_bytes()))
    labels = json.loads((HERE/"judgments.json").read_bytes())
    arms = json.loads((HERE/"predictions.json").read_bytes())
    arms["revised"] = observed
    scored = {split: {arm: score(split, labels, results) for arm, results in arms.items()}
              for split in ("calibration", "holdout")}
    changes = {}
    for repo, row in observed.items():
        for task in ("testing", "analysis"):
            old = arms["linked"][repo][task]
            if old != row[task]:
                changes[repo+"#"+task] = [old, row[task], labels[repo][task]["verdict"]]
    print(json.dumps(dict(exposedSplits=scored, changes=changes), indent=2, sort_keys=True))
