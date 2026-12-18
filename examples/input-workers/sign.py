"""Check two publisher signatures and controller policy in an isolated fixture.

This test creates all the keys, bytes and permissions locally. A real reader
gets its policy and approved manifest digest independently of the producer.
"""

import hashlib
import json
import os
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

from demo import PORTAL


READER = "declared:example.org/reader"
PARENT = "declared:example.org/ci"
SALES = "declared:example.org/sales"
STATE = "tree:inventory-17"
JOBS = [
    "seikika",
    "report",
    "portal",
    "--tree",
    "--fixtures",
    "-o",
    "snapshot",
    "--input-state",
    STATE,
]


def encode(value):
    """Serialize the signing tuple as compact UTF-8 with no final newline."""
    return json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode()


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def issue(key):
    """Return the raw public key after validating OpenSSL's Ed25519 SPKI prefix."""
    subprocess.run(
        ["openssl", "genpkey", "-algorithm", "Ed25519", "-out", key], check=True
    )
    der = subprocess.check_output(
        ["openssl", "pkey", "-in", key, "-pubout", "-outform", "DER"]
    )
    prefix = bytes.fromhex("302a300506032b6570032100")
    if len(der) != len(prefix) + 32 or not der.startswith(prefix):
        raise ValueError("expected an Ed25519 public key")
    return "ed25519:" + der[len(prefix) :].hex()


def attest(key, raw, path, publisher, reader, ancestors, expires):
    """Publisher signs the digest, audience and authorized forwarding route."""
    message = key.with_suffix(".message")
    message.write_bytes(
        encode(
            [
                "seikika.dataset-attestation/1",
                digest(raw),
                path,
                publisher,
                reader,
                ancestors,
                expires,
            ]
        )
    )
    signature = subprocess.check_output(
        [
            "openssl",
            "pkeyutl",
            "-sign",
            "-rawin",
            "-inkey",
            key,
            "-in",
            message,
        ]
    )
    return {"signature": signature.hex(), "expiresAt": expires}


def grant(public, raw, publisher, issuer, scope, state, expires):
    """Only auto-pin parts here because we made the entire fixture ourselves."""
    pins = {}
    for part in json.loads(raw)["parts"]:
        if part["type"] != "seikika.dataset/1" and part["source"] != "inventory":
            pins.setdefault(part["type"], {})[part["source"]] = part["sha256"]
    return {
        "publisher": publisher,
        "key": public,
        "issuer": issuer,
        "scope": scope,
        "state": state,
        "expiresAt": expires,
        "pins": pins,
        "records": {
            "inventory": {
                "project": {
                    "project:api": {
                        "fields": ["name", "tier"],
                        "fixed": {"name": "api"},
                    }
                }
            }
        },
    }


class SignedTree(unittest.TestCase):
    def report(self, *args):
        return subprocess.run(
            [*JOBS, *args],
            cwd=self.root,
            env={"PATH": os.environ["PATH"]},
            capture_output=True,
            timeout=30,
            text=True,
        )

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / ".git").mkdir()
        edge = "federation: {components: {sales: {directory: service, portal: seikika.yaml}}}"
        for name, extra, tier in [("portal", edge, 1), ("portal/service", "", 2)]:
            base = self.root / name
            (base / "fixtures").mkdir(parents=True)
            (base / "seikika.yaml").write_text(PORTAL + extra)
            (base / "fixtures/inventory.ndjson").write_bytes(
                encode(
                    {
                        "type": "record",
                        "kind": "project",
                        "externalId": "project:api",
                        "data": {"name": "api", "tier": tier},
                    }
                )
                + b"\n"
            )

        result = self.report(
            "--export-dataset",
            "data",
            "--dataset-issuer",
            "ci",
            "--dataset-scope",
            "org",
            "--dataset-id",
            "run-17",
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.expected = json.loads(result.stdout)
        self.data = self.root / "data"
        (self.root / "origin.json").write_bytes(
            encode({"kind": "directory", "path": "data"})
        )
        self.policy = {
            "format": "seikika.dataset-grants/1",
            "reader": READER,
            "revokedKeys": [],
            "grants": {},
            "attestations": {},
        }
        self.expires = int(time.time()) + 900
        self.tree()

    def tree(self):
        """Give the child a distinct issuer, scope, source revision and signing key."""
        manifest = self.data / "dataset.json"
        parent = json.loads(manifest.read_bytes())
        child = next(p for p in parent["parts"] if p["type"] == "seikika.dataset/1")
        sales = json.loads((self.data / (child["sha256"] + ".json")).read_bytes())
        sales.update(
            issuer="sales", scope="team", state={"scheme": "sql", "value": "sales-15"}
        )
        self.sales = encode(sales)
        self.enroll_sales("sales.pem")
        child["sha256"] = digest(self.sales)
        (self.data / (child["sha256"] + ".json")).write_bytes(self.sales)

        raw = encode(parent)
        manifest.write_bytes(raw)
        self.pin = digest(raw)
        key = self.root / "ci.pem"
        self.policy["grants"]["."] = grant(
            issue(key), raw, PARENT, "ci", "org", STATE, self.expires
        )
        self.policy["attestations"]["."] = attest(
            key, raw, ".", PARENT, READER, [], self.expires
        )

    def enroll_sales(self, name):
        key = self.root / name
        self.policy["grants"]["./sales"] = grant(
            issue(key), self.sales, SALES, "sales", "team", "sql:sales-15", self.expires
        )
        self.policy["attestations"]["./sales"] = attest(
            key, self.sales, "./sales", SALES, READER, [PARENT], self.expires
        )

    def read(self, failure=None):
        (self.root / "grants.json").write_bytes(encode(self.policy))
        result = self.report(
            "--dataset",
            "cache",
            "--dataset-origin",
            "origin.json",
            "--dataset-grants",
            "grants.json",
            "--inputs-sha256",
            self.pin,
            "--max-input-age",
            "3600",
        )
        if failure:
            self.assertEqual(result.returncode, 2, result.stderr)
            self.assertEqual(result.stdout, "")
            self.assertIn(failure, result.stderr)
            return
        self.assertEqual(result.returncode, 0, result.stderr)
        actual = json.loads(result.stdout)
        self.assertEqual(actual["children"][0]["key"], "sales")
        self.assertEqual(actual["scores"], self.expected["scores"])
        self.assertEqual(
            actual["children"][0]["report"]["scores"],
            self.expected["children"][0]["report"]["scores"],
        )

    def test_signed_tree(self):
        self.read()
        # A directory origin must exist. Leave it empty to prove all later
        # verifications use only cached bytes and the current grants.
        self.data.rename(self.root / "offline")
        self.data.mkdir()
        self.policy["reader"] = "declared:example.org/other"
        self.read("invalid dataset publisher signature")
        self.policy["reader"] = READER
        statements = self.policy["attestations"]
        approved = statements["./sales"]
        statements["./sales"] = attest(
            self.root / "sales.pem",
            self.sales,
            "./sales",
            SALES,
            READER,
            [],
            self.expires,
        )
        self.read("invalid dataset publisher signature")
        statements["./sales"] = approved
        sales = self.policy["grants"]["./sales"]
        fixed = sales["records"]["inventory"]["project"]["project:api"]["fixed"]
        fixed["name"] = "other"
        self.read("outside granted fields")
        fixed["name"] = "api"
        self.policy["revokedKeys"].append(sales["key"])
        self.read("revoked or conflicting")
        self.enroll_sales("replacement.pem")
        self.read()
        print(
            "Accepted both publishers. Rejected wrong reader, route, fixed field and revoked key."
        )
        print("Accepted the rotated key with the same cached data.")


if __name__ == "__main__":
    unittest.main()
