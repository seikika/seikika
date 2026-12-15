"""Score one frozen claim per task against an independently inspected source revision."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

HERE = Path(__file__).parent
SAMPLE = json.loads((HERE/"sample.json").read_text())


def metrics(expected, observed, keys):
    if set(expected) != set(keys) or set(observed) != set(keys) or len(keys) != len(set(keys)):
        raise ValueError("Missing, extra or duplicate task")
    counts = Counter()
    for key in keys:
        truth, pred = expected[key], observed[key]
        if truth not in ("yes", "no", "uncertain") or pred not in ("pass", "unknown", "fail"):
            raise ValueError("Bad label")
        counts[truth + "/" + pred] += 1
    tp = counts["yes/pass"]
    positives = sum(counts["yes/"+v] for v in ("pass", "unknown", "fail"))
    claimed = sum(counts[v+"/pass"] for v in ("yes", "no", "uncertain"))
    precision = tp/claimed if claimed else None
    recall = tp/positives if positives else None
    negative = counts["yes/fail"] + counts["no/fail"] + counts["uncertain/fail"]
    incorrect = (counts["yes/fail"]+counts["uncertain/fail"])/negative if negative else None
    accepted = (precision is not None and precision >= .98 and recall is not None and recall >= .90
                and (incorrect is None or incorrect <= .02))
    return dict(counts=dict(counts), precision=precision, recall=recall, incorrectFailures=incorrect, accepted=accepted)


def controls():
    truth = dict(a="yes", b="no", c="yes")
    def check(values):
        try:
            return metrics(truth, dict(zip("abc", values)), list("abc"))["accepted"]
        except ValueError:
            return False
    return dict(benchmarkSha256=sha256(Path(__file__).read_bytes()).hexdigest(),
                good=check(["pass","unknown","pass"]), always=check(["pass"]*3),
                empty=check([]), omit=check(["unknown"]*3), falseAlarm=check(["fail","unknown","pass"]))


def score(split, labels, predictions):
    expected, actual, keys = {}, {}, []
    for r in SAMPLE:
        if r["split"] != split:
            continue
        repo, sha = r["repo"], r["sha"]
        label, output = labels[repo], predictions[repo]
        if label["sha"] != sha or output["sha"] != sha:
            raise ValueError("Cross-revision comparison")
        for target in ("testing", "analysis"):
            key = repo+"#"+target
            keys.append(key)
            if not label[target]["evidence"].strip():
                raise ValueError("Missing review evidence")
            expected[key] = label[target]["verdict"]
            actual[key] = output[target]
    return metrics(expected, actual, keys)


if __name__ == "__main__":
    if sys.argv[1:] == ["controls"]:
        result = controls()
    else:
        split, ref, pred = sys.argv[1:]
        if split not in ("calibration", "holdout"):
            raise ValueError(split)
        result = score(split, json.loads(Path(ref).read_text()), json.loads(Path(pred).read_text()))
    print(json.dumps(result, indent=2, sort_keys=True))
