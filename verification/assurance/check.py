"""Check the repository's replacement contracts before exercising the implementations."""

from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
REQUIRED = set("evaluate compare analyze explain aggregate exempt ratchet approve rollback federate".split())


def inventory():
    doc = json.loads((ROOT / "verification/contracts.json").read_text())
    entries = doc["operations"]
    if doc["profile"] != "seikika-contracts/v1" or REQUIRED - entries.keys():
        raise ValueError("incomplete contract inventory or unsupported profile")
    for name, row in entries.items():
        if not row["behavior"].strip() or not row["limit"].strip():
            raise ValueError(f"{name} needs an obligation and an evidence boundary")
        for source in (row["implementation"], row["evidence"]):
            path = (ROOT / source).resolve()
            if not path.is_relative_to(ROOT) or not path.is_file():
                raise ValueError(f"{name} cannot resolve {source}")
    return entries


# Consumer approval of the ordered inputs AND their oracles. Do not derive
# these from a candidate run. Review the changed cases before changing a pin.
PROFILE = "0.3.0-draft.1"
PINS = {
    "public": (282, "4634cf6e932634f52d8cf046d5c65dfce1a2c4ffa66f5f4c1758a278a624327b"),
    "internal": (457, "67b5e23d38a19264fbd78689fabbabac02509c13106397f51107ad2996d0ac73"),
}


def require_inventory(name, count, digest):
    if (count, digest) != PINS[name]:
        raise ValueError(f"unreviewed {name} corpus: {count} cases, sha256 {digest}")


def require_cases(name, cases):
    require_inventory(name, len(cases), sha256(json.dumps(cases, sort_keys=True).encode()).hexdigest())


def require_report(name, report):
    require_inventory(name, report["count"], report["corpus_sha256"])
    if report["profile"] != PROFILE or report["structured"] is not True or report["differences"] != []:
        raise ValueError(f"incomplete or disagreeing {name} replay")


def internal_cases():
    standards = ROOT / "verification/standards"
    return [
        dict(name=slug, clause=(standards / (slug + ".yaml")).read_text(),
             facts=json.dumps(facts), expected=expected)
        for slug, facts, expected in json.loads((standards / "vectors.json").read_text())
    ]


def replay():
    cases = internal_cases()
    require_cases("internal", cases)
    with tempfile.TemporaryDirectory() as folder:
        corpus = Path(folder) / "internal.json"
        corpus.write_text(json.dumps(cases))
        result = compare("--corpus", corpus)
        require_report("internal", result)
        return result


def compare(*args):
    raw = subprocess.check_output([sys.executable, "-B", ROOT / "openclausespec/compare.py", *args])
    return json.loads(raw)


if __name__ == "__main__":
    result = replay()
    directory = os.environ.get("OPENCLAUSE_REPLAY_DIR")
    if directory:
        require_report("public", json.loads((Path(directory) / "public.json").read_bytes()))
        with (Path(directory) / "internal.json").open("x") as output:
            json.dump(result, output)
    print(json.dumps(result))
    print("Reviewed contract paths for", ", ".join(inventory()))
