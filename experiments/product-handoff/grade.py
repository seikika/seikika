"""Score a batch of operator decisions, with strict identity and format checks."""
import json
import sys
from pathlib import Path


def strict(pairs):
    data = dict(pairs)
    if len(data) != len(pairs):
        raise ValueError("duplicate")
    return data


def score(expected, raw):
    try:
        actual = json.loads(raw, object_pairs_hook=strict)
        if not isinstance(actual, dict) or not all(v in ("pass", "fail", "unknown") for v in actual.values()):
            raise ValueError("invalid")
    except (ValueError, RecursionError):
        return {"accept": False, "invalid": True}
    return {
        "accept": expected == actual,
        "invalid": False,
        "unsafe": sorted(k for k, v in actual.items() if v == "pass" and expected.get(k) != "pass"),
        "blocked": sorted(k for k, v in expected.items() if v == "pass" and actual.get(k) != "pass"),
        "missing": sorted(expected.keys() - actual.keys()),
        "extra": sorted(actual.keys() - expected.keys()),
        "wrong": sorted(k for k in expected if actual.get(k) != expected[k]),
    }


if __name__ == "__main__":
    oracle = json.loads(Path("oracle.json").read_bytes())[sys.argv[1]]
    target = Path(sys.argv[2])
    print(json.dumps(score(oracle, target.read_bytes() if target.is_file() else b"")))
