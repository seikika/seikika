"""Grade sets of terminal routes, including both callers, without double counting aliases."""
import hashlib
import json
from pathlib import Path
import re
import sys


def unique(items):
    if len(dict(items)) != len(items):
        raise ValueError("duplicate key")
    return dict(items)


def parse(raw, keys):
    data = json.loads(raw, object_pairs_hook=unique)
    if not isinstance(data, dict) or set(data) != set(keys):
        raise ValueError("key mismatch")
    for pair in data.values():
        if not isinstance(pair, list) or len(pair) != 2:
            raise ValueError("need both callers")
        for routes in pair:
            if not isinstance(routes, list) or not all(
                isinstance(x, str) and re.fullmatch(r"direct|(?:npm|mise|just|make|task|cargo):[^\s]+", x)
                for x in routes
            ) or len(set(routes)) != len(routes):
                raise ValueError("invalid routes")
            routes.sort()
    return data


def grade(answer, truth):
    out = dict(pairs=0, exact=0, active=0, recovered=0, tp=0, fp=0, fn=0,
               shared=0, shared_tp=0, shared_fp=0)
    for key, expected in truth.items():
        actual = answer[key]
        out["pairs"] += 1
        out["exact"] += actual == expected
        out["active"] += any(expected)
        out["recovered"] += any(expected) and actual == expected
        for x, y in zip(actual, expected):
            out["tp"] += len(set(x) & set(y))
            out["fp"] += len(set(x) - set(y))
            out["fn"] += len(set(y) - set(x))
        found, want = [set(a).intersection(b) - {"direct"} for a, b in (actual, expected)]
        out["shared"] += len(want)
        out["shared_tp"] += len(found & want)
        out["shared_fp"] += len(found - want)
    return out


def controls():
    result = {"benchmarkSha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest()}
    truth = {"x": [["direct", "npm:lint"], ["npm:lint"]], "y": [[], []]}
    raw = json.dumps(truth)
    for key, case in {"correct": raw.replace('"direct", "npm:lint"', '"npm:lint", "direct"'),
                      "wrongTask": raw.replace("npm:lint", "npm:test"),
                      "duplicate": '{"x": 1,' + raw[1:], "incomplete": "{}",
                      "malformed": raw.replace('"direct"', 'true'),
                      "empty": json.dumps(dict.fromkeys(truth, [[], []])),
                      "invented": raw.replace('[[], []]', '[["direct"], []]')}.items():
        try:
            scores = grade(parse(case, truth), truth)
            result[key] = scores["exact"] == len(truth) and scores["fp"] == scores["fn"] == 0
        except ValueError:
            result[key] = False
    return result


if __name__ == "__main__":
    if sys.argv[1:] == ["controls"]:
        print(json.dumps(controls(), indent=2, sort_keys=True))
    else:
        ref = Path(sys.argv[1]).read_text()
        labels = parse(ref, json.loads(ref))
        print(json.dumps(grade(parse(Path(sys.argv[2]).read_text(), labels), labels)))
