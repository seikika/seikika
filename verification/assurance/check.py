"""Check the repository's replacement contracts before exercising the implementations."""

import json
from pathlib import Path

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


if __name__ == "__main__":
    print("Reviewed contract paths for", ", ".join(inventory()))
