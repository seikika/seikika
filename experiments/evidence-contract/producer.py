"""Encode one draft packet from already measured Rust rows. No execution or private keys."""

from datetime import datetime
from hashlib import sha256
import json
import sys


def compact(value):
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False, allow_nan=False)


def stamp(text):
    return int(datetime.strptime(text, "%Y-%m-%dT%H:%M:%S%z").timestamp())


def encode(plan, receipt, index):
    if plan["minor"] != 0:
        raise ValueError("this producer only implements draft 0.0")
    if (
        receipt["status"] != "completed"
        or receipt["attempt"] != plan["parts"][index]["measurement"]
        or any(receipt[k] != plan[k] for k in ("task", "subject"))
    ):
        raise ValueError("wrong or incomplete measurement")
    expected = sorted(key for part in plan["parts"] for key in part["ids"])
    if (
        receipt["format"] != "internal-self-receipt"
        or receipt["producer"] != "seikika-self-portal"
        or any(
            r["type"] != "record" or r["kind"] != "crate-coverage"
            for r in receipt["records"]
        )
        or sorted(r["externalId"] for r in receipt["records"]) != expected
    ):
        raise ValueError("unexpected capture or roster")
    rows = [
        {
            "id": r["externalId"],
            "at": stamp(r["observed_at"]),
            "value": r["data"]["linePercent"],
        }
        for r in receipt["records"]
        if r["kind"] == "crate-coverage"
        and r["externalId"] in plan["parts"][index]["ids"]
    ]
    return compact(
        {
            "version": [0, 0],
            "requires": [],
            "intent": sha256(
                (
                    "seikika-trial\n"
                    + json.dumps(plan, separators=(",", ":"), sort_keys=True)
                ).encode()
            ).hexdigest(),
            "index": index,
            "status": "complete",
            "captured": stamp(receipt["observedAt"]),
            "rows": rows,
            "extensions": {},
        }
    )


if __name__ == "__main__":
    sys.stdout.write(encode(**json.load(sys.stdin)))
