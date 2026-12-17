"""Draft 0 JSON-lines codec for Python 3.11+ and OpenSSL 3 on Linux."""

import hashlib
import json
import re
import subprocess
import sys
from base64 import b64decode, b64encode
from pathlib import Path
from tempfile import TemporaryDirectory

LABEL = re.compile(r"[a-zA-Z0-9:_.-]{1,160}")
MAX_BODY = 1_048_576


def require(condition):
    if not condition:
        raise ValueError("invalid request")


def integer(value, limit=2**53 - 1):
    require(type(value) is int and 0 <= value <= limit)
    return value


def compact(value, *, sort=False):
    return json.dumps(value, separators=(",", ":"), sort_keys=sort)


def unique(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs))
    return obj


def decode(text):
    raw = b64decode(text, validate=True)
    require(b64encode(raw).decode() == text)
    return raw


def ed25519(key, body, signature=None):
    # Ed25519 requires a seekable message file. Only the key goes through stdin.
    with TemporaryDirectory() as tmp:
        message = Path(tmp, "body")
        message.write_bytes(body.encode("ascii"))
        args = [
            "openssl",
            "pkeyutl",
            "-rawin",
            "-in",
            message,
            "-inkey",
            "/dev/stdin",
            "-keyform",
            "DER",
            "-passin",
            "pass:",
        ]
        if signature is None:
            args.append("-sign")
        else:
            sig = Path(tmp, "signature")
            sig.write_bytes(signature)
            args.extend(["-verify", "-pubin", "-sigfile", sig])
        return subprocess.run(args, input=decode(key), capture_output=True)


def canonical(plan, digest, data, oldest=0):
    """Rebuild from the plan, retaining only the fields a producer controls."""
    index = integer(data["index"], len(plan["parts"]) - 1)
    captured = integer(data["captured"])
    require(oldest <= captured)
    missing = set(plan["parts"][index]["ids"])
    rows = []
    require(isinstance(data["rows"], list))
    for row in data["rows"]:
        name, at, value = row["id"], integer(row["at"]), row["value"]
        missing.remove(name)  # Also rejects duplicates and unplanned IDs.
        require(oldest <= at <= captured)
        if plan["mode"] == "delete":
            require(value is None)
        else:
            integer(value, 100)
        rows.append({"id": name, "at": at, "value": value})
    require(not missing)

    extensions = data["extensions"]
    require(isinstance(extensions, dict))
    for key, value in extensions.items():
        require(LABEL.fullmatch(key) and LABEL.fullmatch(value))
    body = compact(
        {
            "version": [0, plan["minor"]],
            "requires": [],
            "intent": digest,
            "index": index,
            "status": "complete",
            "captured": captured,
            "rows": rows,
            "extensions": dict(sorted(extensions.items())),
        }
    )
    require(len(body) <= MAX_BODY)  # Canonical bodies are ASCII.
    return body


def authorized(policy, plan, part, packet):
    signature = decode(packet["signature"])
    require(len(signature) == 64)
    return any(
        grant["scope"] == plan["scope"]
        and grant["producer"] == part["producer"]
        and plan["mode"] in grant["modes"]
        and ed25519(grant["key"], packet["body"], signature).returncode == 0
        for grant in policy["trust"]
    )


def read(plan, digest, policy, packets):
    require(plan["minor"] <= policy["minor"])
    require(isinstance(packets, list) and len(packets) == len(plan["parts"]))
    oldest = policy["now"] - policy["maxAge"]
    captures = {}
    bodies = {}
    for packet in packets:
        require(isinstance(packet, dict) and packet.keys() == {"body", "signature"})
        body = packet["body"]
        require(isinstance(body, str) and len(body) <= MAX_BODY and body.isascii())
        data = json.loads(body, object_pairs_hook=unique)
        require(canonical(plan, digest, data, oldest) == body)
        index, captured = data["index"], data["captured"]
        require(index not in bodies and captured <= policy["now"])
        part = plan["parts"][index]
        pair = part["producer"], part["measurement"]
        require(captures.setdefault(pair, captured) == captured)
        require(authorized(policy, plan, part, packet))
        bodies[index] = body
    return {"ok": True, "bodies": [bodies[i] for i in range(len(packets))]}


def respond(request):
    plan = request["plan"]
    integer(plan["minor"], 2)
    require(plan["mode"] in ("observe", "upsert", "snapshot", "delete"))
    intent = "seikika-trial\n" + compact(plan, sort=True)
    digest = hashlib.sha256(intent.encode()).hexdigest()
    if request["op"] == "produce":
        body = canonical(plan, digest, request)
        signed = ed25519(request["privateKey"], body)
        signed.check_returncode()
        require(len(signed.stdout) == 64)
        return {
            "ok": True,
            "body": body,
            "signature": b64encode(signed.stdout).decode(),
        }
    require(request["op"] == "read")
    require(set(request) == {"op", "plan", "policy", "packets"})
    return read(plan, digest, request["policy"], request["packets"])


if __name__ == "__main__":
    for line in sys.stdin.buffer:
        try:
            result = respond(json.loads(line.decode(), object_pairs_hook=unique))
        except (
            ValueError,
            TypeError,
            KeyError,
            RecursionError,
            OSError,
            subprocess.SubprocessError,
        ):
            result = {"ok": False}
        print(compact(result), flush=True)
