"""Generate a replay-only Seikika package from a scoped list operation and field map."""

import argparse
import json
from pathlib import Path
import re
import shutil
import tempfile


from refresh import check, decode, PACKAGES

ADAPTER = '''"""Replay a complete list exported by a trusted SDK client."""
import json
from pathlib import Path

SPEC = json.loads(Path(__file__).with_name("mapping.json").read_text())
PROVIDER = SPEC["provider"]
KINDS = (SPEC["kind"],)


def counts(raw):
    kind = SPEC["kind"]
    if set(raw) != {kind}:
        raise ValueError("expected one complete resource list")
    return {kind: len(raw[kind])}


def normalize(scope, raw, owners):
    for item in raw[SPEC["kind"]]:
        if item[SPEC["scope"]] != scope:
            raise ValueError("wrong provider scope")
        yield SPEC["kind"], item[SPEC["id"]], item[SPEC["title"]], item[SPEC["region"]]
'''


def generate(doc, mapping, out):
    check(
        set(mapping)
        == {"provider", "kind", "id", "scope", "title", "region", "operation"},
        "invalid mapping",
    )
    provider = mapping["provider"]
    check(all(isinstance(v, str) and v for v in mapping.values()), "invalid value")
    for name in (provider, mapping["kind"]):
        check(re.fullmatch(r"[a-z][a-z0-9-]{0,30}", name), "invalid name")
    check(not (PACKAGES / ("cloud-" + provider)).exists(), "reserved provider")
    if "openapi" in doc:
        check(doc["openapi"].startswith("3."), "expected OpenAPI 3")
        operations = [
            path["get"]
            for path in doc["paths"].values()
            if path.get("get", {}).get("operationId") == mapping["operation"]
        ]
        check(len(operations) == 1, "choose one GET operation")
        schema = operations[0]["responses"]["200"]["content"]["application/json"][
            "schema"
        ]
        check(
            schema["type"] == "array" and schema["items"]["type"] == "object",
            "expected inline array",
        )
        fields = schema["items"]["properties"]
        check(
            all(
                fields[mapping[k]]["type"] == "string"
                for k in ("scope", "id", "region", "title")
            ),
            "expected string fields",
        )
    else:
        check(
            set(doc) == {"operation", "items"}
            and doc["operation"] == mapping["operation"],
            "wrong SDK example",
        )
        check(isinstance(doc["items"], list) and doc["items"], "need sample rows")
        check(
            all(
                isinstance(row[mapping[k]], str) and row[mapping[k]].strip()
                for row in doc["items"]
                for k in ("scope", "id", "region", "title")
            ),
            "invalid SDK field",
        )
    check(not out.exists() and not out.is_symlink(), "refuse existing output")
    with tempfile.TemporaryDirectory(dir=out.parent) as tmp:
        root = Path(tmp) / ("cloud-" + provider)
        (root / "fragments").mkdir(parents=True)
        (root / "mapping.json").write_text(json.dumps(mapping, indent=2) + "\n")
        (root / "collect.py").write_text(ADAPTER)
        for rel in ("seikika-package.yaml", "fragments/connector.yaml"):
            text = (PACKAGES / "cloud-gcp" / rel).read_text().replace("gcp", provider)
            (root / rel).write_text(text)
        shutil.move(root, out)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("source", "mapping", "out"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    generate(
        decode(args.source.read_bytes()), decode(args.mapping.read_bytes()), args.out
    )
