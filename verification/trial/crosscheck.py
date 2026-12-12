"""Independent check of the four known fixtures. No Rust or Seikika process."""
from base64 import b64decode
import json
from pathlib import Path
import runpy
import sys

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
import yaml

spec, capture = map(Path, sys.argv[1:])
decide = runpy.run_path(str(spec / "reference.py"))["decide"]
inventory = json.loads((capture / "inventory.json").read_text())
for artifact, name, expected, decisions in [
    ("click-xml.json", "click", inventory["click"], ["pass", "unknown", "pass"]),
    ("click-events.json", "click", inventory["click"], ["pass", "fail", "pass"]),
    ("itoa.json", "itoa", inventory["itoa"], ["pass", "pass", "fail"]),
    ("itoa-edited.json", "itoa", inventory["modified"], ["pass", "pass", "pass"]),
]:
    envelope = json.loads((capture / artifact).read_text())
    payload = b64decode(envelope["payload"], validate=True)
    if envelope["payloadType"] != "application/vnd.in-toto+json":
        raise ValueError("unexpected payload type")
    key = Ed25519PublicKey.from_public_bytes(bytes.fromhex(expected["key"]))
    signature, = envelope["signatures"]
    header = f'DSSEv1 28 application/vnd.in-toto+json {len(payload)} '.encode()
    key.verify(b64decode(signature["sig"], validate=True), header + payload)
    statement = json.loads(payload)
    if statement["_type"] != "https://in-toto.io/Statement/v1" or statement["subject"] != [{
        "name": name, "digest": {"sha256": expected["sha256"]},
        "annotations": {"scope": expected["scope"], "challenge": expected["challenge"]},
    }]:
        raise ValueError("subject or type mismatch")
    results = []
    for standard in ("suite", "selection", "twelve"):
        clause = yaml.safe_load((capture / "policy" / (standard + ".yaml")).read_text())
        if statement["predicateType"] != clause["evidence"]:
            raise ValueError("unrecognized measurement")
        results.append(decide(clause["require"], statement["predicate"]))
    if results != decisions:
        raise AssertionError((artifact, decisions, results))
    print(artifact, *results)
