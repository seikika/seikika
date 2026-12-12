"""Sample adapter for original provider. Usage: python3 handoff/check.py sample.json"""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def decide(facts):
    base = Path(__file__).resolve().parent
    with tempfile.TemporaryDirectory() as directory:
        subject = Path(directory) / "facts.json"
        subject.write_text(json.dumps(facts))
        assertion = Path(directory) / "statement.json"
        assertion.write_text(json.dumps({
            "_type": "https://in-toto.io/Statement/v1",
            "subject": [{"name": ".", "digest": {"sha256": hashlib.sha256(subject.read_bytes()).hexdigest()}}],
            "predicateType": "https://example.org/observation/v1", "predicate": facts,
        }))
        run = subprocess.run([base / "seikika-verify", "verify", base / "rule.yaml",
                              subject, assertion, "--json"], text=True, capture_output=True)
        return json.loads(run.stdout)["status"]


def main(path):
    doc = json.loads(Path(path).read_text())
    out = {}
    for name, edition in doc["roster"].items():
        records = [r for r in doc["records"] if r["name"] == name]
        if len(records) == 1 and records[0]["edition"] == edition and records[0]["contract"] == "v1":
            out[name] = decide(records[0]["facts"])
        else:
            out[name] = "unknown"
    print(json.dumps(out))


if __name__ == "__main__":
    main(sys.argv[1])
