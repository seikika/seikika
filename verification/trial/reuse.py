"""Cost of retaining the same observations in a trusted cache and signed envelopes."""

import base64
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile

import transfer


def encode(data):
    return json.dumps(data, sort_keys=True, separators=(",", ":")).encode()


def digest(data):
    return sha256(data).hexdigest()


def decision(slug, facts):
    key, goal = ("automount", False) if slug == "token" else ("statements", 0)
    if key not in facts or type(facts[key]) is not type(goal):
        return "unknown"
    return "pass" if facts[key] == goal else "fail"


def compare(binary, data, root):
    transfer.binary = binary
    counts = {"statements": 0}
    with tempfile.TemporaryDirectory() as tmp:
        transfer.exercise(Path(tmp), data)
    signed, cached = {}, {}
    raw_size = 0
    for tool, slug in transfer.tools.items():
        group = data[tool]
        authority = group["key"]
        cached[tool] = {}
        for name, (source, verdict, facts) in transfer.fixtures(tool):
            envelope = group["receipts"][name]
            raw = base64.b64decode(envelope["payload"], validate=True)
            raw_size += len(raw)
            statement = json.loads(raw)
            if (
                statement["subject"][0]["digest"]["sha256"] != digest(source.encode())
                or encode(statement["predicate"]) != encode(facts)
                or decision(slug, facts) != verdict
            ):
                raise ValueError(name)
            signed[(tool, name)] = len(encode(envelope))
            cached[tool][name] = statement
            if tool != "eslint" or name != "nested":
                continue
            subject = root / "nested.js"
            subject.write_text(source)
            receipt = root / "receipt.json"
            profile = root / "profile"
            profile.write_text(json.dumps(group["profile"], sort_keys=True))
            args = [
                "verify",
                transfer.here / "debugger.yaml",
                subject,
                receipt,
                "--profile",
                profile,
                "--name",
                name,
                "--key",
                authority,
                "--json",
            ]
            receipt.write_bytes(encode(envelope))
            measured = json.loads(transfer.cli(*args, exit_code=1))["rows"][0]
            if measured["status"] != "fail" or measured["facts"] != facts:
                raise ValueError("bad control")
            # Keep both the subject digest and signer identity. Substitute only the count.
            changed = raw.replace(b'"statements": 2', b'"statements": 0')
            if json.loads(changed) != dict(statement, predicate=counts):
                raise ValueError("failed to substitute count")
            forged = dict(envelope, payload=base64.b64encode(changed).decode())
            receipt.write_bytes(encode(forged))
            rejected = json.loads(transfer.cli(*args, exit_code=2))["rows"][0]
            if rejected["basis"] != "invalid_signature":
                raise ValueError(rejected)
    trusted_pin = digest(encode(cached))
    print(
        len(signed),
        "statements",
        sum(len(encode(v)) for group in cached.values() for v in group.values()),
        "bytes compact,",
        raw_size,
        "bytes as produced,",
        sum(signed.values()),
        "bytes signed",
    )
    cached["eslint"]["nested"]["predicate"] = counts
    if (
        decision("debugger", cached["eslint"]["nested"]["predicate"]) != "pass"
        or digest(encode(cached)) == trusted_pin
    ):
        raise ValueError("unexpected cache result")
    print(
        "Substitution: loose cache pass, pinned cache digest mismatch, signed receipt invalid_signature"
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        compare(
            Path(sys.argv[1]).resolve(),
            json.loads((transfer.here / "transfer.json").read_bytes()),
            Path(tmp),
        )
