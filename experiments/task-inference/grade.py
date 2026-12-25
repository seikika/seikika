"""Exact paired task routes. No inference about what CI actually ran."""
import json
import hashlib
import re
import sys
from pathlib import Path

# terminal named task or direct, none, broken or unknown. Each pair is [CI, agent].
ANSWERS = {
    "a": [["npm:types", "npm:types"], ["direct", "npm:types"]],
    "b": [["mise:lint", "mise:lint"], ["broken", "mise:lint"]],
    "c": [["npm:lint", "direct"], ["npm:lint", "direct"]],
    "d": [["npm:validate", "npm:validate"], ["none", "none"]],
    "e": [["direct", "direct"], ["broken", "direct"]],
    "f": [["unknown", "unknown"], ["direct", "unknown"]],
    "g": [["none", "none"], ["direct", "none"]],
    "h": [["mise:compile", "mise:compile"], ["mise:compile", "mise:compile"]],
}


def unique(items):
    if len(dict(items)) != len(items):
        raise ValueError("duplicate key")
    return dict(items)


def grade(rows):
    if not isinstance(rows, dict) or rows.keys() != ANSWERS.keys():
        raise ValueError("wrong cases")
    summary = {}
    for index, phase in enumerate(["initial", "changed"]):
        misses = []
        for key, pair in rows.items():
            if (not isinstance(pair, list) or len(pair) != 2 or
                    not isinstance(pair[index], list) or len(pair[index]) != 2 or
                    any(not isinstance(x, str) or not re.fullmatch(r"(?:npm|mise):[\w:-]+|none|unknown|direct|broken", x) for x in pair[index])):
                raise ValueError("wrong phases or callers")
            if pair[index] != ANSWERS[key][index]:
                misses.append(key)
        summary[phase] = {"exact": 8-len(misses), "misses": sorted(misses)}
    summary["pass"] = all(d["exact"] >= 7 and all(k == "d" for k in d["misses"])
                          for d in summary.values())
    return summary


def controls():
    result = {"benchmarkSha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest()}
    raw = json.dumps(ANSWERS)
    for key, body in {"correct": raw, "wrongTask": raw.replace("npm:types", "npm:test"),
                      "stale": json.dumps({k:[v[0], v[0]] for k,v in ANSWERS.items()}),
                      "incomplete": "{}", "malformed": raw.replace('"direct"', 'false', 1),
                      "duplicate": '{"a": null,' + raw[1:]}.items():
        try:
            result[key] = grade(json.loads(body, object_pairs_hook=unique))["pass"]
        except ValueError:
            result[key] = False
    return result


if __name__ == "__main__":
    arg = sys.argv[1]
    print(json.dumps(controls() if arg == "controls" else
                     grade(json.loads(Path(arg).read_text(), object_pairs_hook=unique)),
                     sort_keys=True, indent=2))
