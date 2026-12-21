"""Deterministic source-evidence comparison. No project code executes."""
import hashlib
import json
import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
TOOLS = ("lint", "types", "clippy")
ARMS = ("root", "library", "annotated")


def load(name):
    return json.loads((HERE / name).read_text())


def roster():
    return {(r["repo"], r["sha"], t) for r in load("sample.json") for t in TOOLS}


def index(rows, keys, choices):
    result = {}
    for row in rows:
        key = row["repo"], row["sha"], row["tool"]
        value = row["decision"]
        if key in result or value not in choices or not row["evidence"].strip():
            raise ValueError("duplicate, invalid or unsupported decision")
        result[key] = value
    if set(result) != keys:
        raise ValueError("wrong revision or incomplete roster")
    return result


def score(truth, predictions, keys, recall_bar):
    gold = index(truth, keys, ("yes", "no", "uncertain"))
    found = index(predictions, keys, ("yes", "unknown"))
    positives = {k for k, v in gold.items() if v == "yes"}
    calls = {k for k, v in found.items() if v == "yes"}
    hits = len(calls & positives)
    precision = hits / len(calls) if calls else None
    recall = hits / len(positives) if positives else None
    return dict(hits=hits, predicted=len(calls), confirmed=len(positives),
                uncertain=list(gold.values()).count("uncertain"),
                precision=precision, recall=recall,
                accepted=(precision or 0) >= .98 and (recall or 0) >= recall_bar,
                unsupported=sorted(calls - positives), missed=sorted(positives - calls))


def controls():
    rows = [dict(repo="demo", sha="1", tool=t, evidence="Makefile:1", decision=v)
            for t, v in zip(TOOLS, ["yes", "yes", "no"])]
    keys = {("demo", "1", t) for t in TOOLS}
    good = [*rows[:2], dict(rows[2], decision="unknown")]
    cases = dict(good=good, always=[dict(r, decision="yes") for r in rows],
                 omit=good[:-1], stale=[dict(r, sha="2") for r in good],
                 malformed=[dict(r, evidence="") for r in good],
                 miss=[dict(good[0], decision="unknown"), *good[1:]],
                 duplicate=good + good[:1])
    out = {"benchmarkSha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest()}
    for name, candidate in cases.items():
        try:
            out[name] = score(rows, candidate, keys, .80)["accepted"]
        except ValueError:
            out[name] = False
    return out


def results():
    keys = roster()
    truth, predictions = load("judgments.json"), load("predictions.json")
    paths = load("annotations.json")
    if len(keys) != 90 or set(paths) != {k[0] for k in keys}:
        raise ValueError("incomplete corpus")
    if any(not isinstance(v, list) or len(v) > 5 for v in paths.values()):
        raise ValueError("annotation cap")
    return dict(median=statistics.median(map(len, paths.values())),
                **{arm: score(truth, predictions[arm], keys, .95 if arm == "annotated" else .8)
                   for arm in ARMS})


if __name__ == "__main__":
    print(json.dumps(controls() if sys.argv[1:] == ["controls"] else results(),
                     indent=2, sort_keys=True))
