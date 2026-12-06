"""Emit Seikika stack records from a protected inventory and bounded CI receipts."""

import argparse
import json
from datetime import datetime, timezone
from pathlib import Path
import re
import subprocess
import sys


IMMUTABLE_REVISION = re.compile(r"(?:[a-fA-F0-9]{40}|(?:sha256:)?[a-fA-F0-9]{64})")
SCOPE_FIELDS = (
    "revision",
    "environment",
    "target",
    "owner",
    "durable",
    "framework",
    "policyRevision",
)


def indexed(path):
    rows = json.loads(path.read_text())
    if not isinstance(rows, list):
        raise ValueError(f"{path} must contain an array")
    result = {}
    for row in rows:
        key = row["id"]
        if not isinstance(key, str) or not key or key in result:
            raise ValueError(f"{path} has an empty or duplicate id")
        result[key] = row
    return result


def records(inventory, receipts, now, max_age):
    if not inventory or receipts.keys() - inventory.keys():
        raise ValueError("expected a nonempty inventory covering all receipts")
    targets = set()
    for key, stack in inventory.items():
        for field in ("id", "title", "owner", "environment", "target", "framework"):
            value = stack[field]
            if (
                not isinstance(value, str)
                or not value.strip()
                or value != value.strip()
            ):
                raise ValueError(f"{key} has invalid {field}")
        if not IMMUTABLE_REVISION.fullmatch(stack["revision"]):
            raise ValueError(f"{key} requires a commit SHA or artifact digest")
        scope = (stack["environment"], stack["target"])
        if scope in targets:
            raise ValueError(f"{key} repeats an enrolled environment and target")
        targets.add(scope)
        if not isinstance(stack["durable"], bool):
            raise ValueError(f"{key} requires a boolean durability commitment")
        data = {
            field: stack[field]
            for field in (
                "id",
                "title",
                "framework",
                "environment",
                "target",
                "owner",
                "revision",
                "durable",
            )
        }
        policy_revision = stack.get("policyRevision", "")
        if not isinstance(policy_revision, str) or (
            policy_revision and not IMMUTABLE_REVISION.fullmatch(policy_revision)
        ):
            raise ValueError(f"{key} requires an immutable policyRevision")
        data["policyRevision"] = policy_revision
        data["links"] = stack.get("links", [])
        data["description"] = stack.get("description", "")
        receipt = receipts.get(key)
        data.update(observedAt="", detail="No observation for this stack")
        if receipt:
            observed = datetime.fromisoformat(
                receipt["observedAt"].replace("Z", "+00:00")
            )
            if observed.tzinfo is None or observed.tzinfo.utcoffset(observed) is None:
                raise ValueError(f"{key} requires a timezone-qualified observedAt")
            age = (now - observed).total_seconds()
            data["observedAt"] = observed.isoformat()
            mismatches = [
                field for field in SCOPE_FIELDS if receipt.get(field) != data[field]
            ]
            if not policy_revision:
                data["detail"] = (
                    "Inventory lacks an immutable policyRevision. Record the policy version and re-observe."
                )
            elif type(receipt.get("durable")) is not bool or mismatches:
                data["detail"] = "Receipt scope missing or changed: " + ", ".join(
                    mismatches or ["durable"]
                )
            elif not 0 <= age <= max_age:
                data["detail"] = "Observation is expired or in the future"
            else:
                controls = receipt["controls"]
                if not isinstance(controls, dict):
                    raise ValueError(f"{key} requires a control map")
                for name, result in controls.items():
                    if name not in {
                        "release",
                        "preview",
                        "policy",
                        "drift",
                        "recovery",
                    }:
                        raise ValueError(f"{key} has an unsupported control {name}")
                    if (
                        type(result["passed"]) is not bool
                        or not isinstance(result["detail"], str)
                        or not result["detail"].strip()
                    ):
                        raise ValueError(
                            f"{key}/{name} requires a boolean and evidence reference"
                        )
                    if "findings" in result:
                        items = result["findings"]
                        if (
                            not isinstance(items, list)
                            or any(
                                not isinstance(v, str) or not v.strip() for v in items
                            )
                            or len(set(items)) != len(items)
                            or result["passed"] != (not items)
                        ):
                            raise ValueError(
                                f"{key}/{name} has inconsistent finding identities"
                            )
                data.update(detail=receipt["detail"], controls=controls)
        yield {
            "type": "record",
            "kind": "stack",
            "externalId": f"stack:{key}",
            "data": data,
        }


def producer(parser, value):
    try:
        command = json.loads(value)
    except json.JSONDecodeError as error:
        parser.error(f"--producer is not JSON: {error}")
    if not isinstance(command, list) or not all(isinstance(a, str) for a in command):
        parser.error("--producer must be a JSON list of strings")
    return command


def arguments(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inventory", type=Path)
    parser.add_argument("receipts", type=Path)
    parser.add_argument(
        "--max-age", type=int, default=86400, help="maximum observation age in seconds"
    )
    parser.add_argument(
        "--producer",
        default="[]",
        metavar="JSON-LIST",
        help="run this command, which prints stack records itself, instead of reading the inputs",
    )
    args = parser.parse_args(argv)
    command = producer(parser, args.producer)
    adapter = next((i for i, part in enumerate(command) if Path(part).name == "collect.py"), None)
    if adapter is not None:
        # A portal from before 0.7 ran a copy of this adapter: run the pinned one with its arguments.
        print(
            "the infrastructure package runs its own adapter: set inventory, receipts and "
            "maxAge and drop command",
            file=sys.stderr,
        )
        return arguments(command[adapter + 1 :])
    return args, command


def main():
    args, command = arguments()
    if command:
        try:
            sys.exit(subprocess.run(command, check=False).returncode)
        except OSError as error:
            sys.exit(f"cannot run {command[0]}: {error}")
    for record in records(
        indexed(args.inventory),
        indexed(args.receipts),
        datetime.now(timezone.utc),
        args.max_age,
    ):
        print(json.dumps(record))


if __name__ == "__main__":
    main()
