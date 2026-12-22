"""Time the public impact command on local synthetic signed rosters."""

import argparse
from base64 import b64encode
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

HERE = Path(__file__).resolve().parent
POLICY = HERE / "evidence/policy"
MIME = b"application/vnd.in-toto+json"


def fixtures(root, size):
    signer = Ed25519PrivateKey.generate()
    key = signer.public_key().public_bytes_raw().hex()
    roster, expected = {}, {}
    for i in range(1, size + 1):
        name = f"repo-{i}"
        digest = sha256(name.encode()).hexdigest()
        receipt = name + ".json"
        roster[name] = dict(sha256=digest, key=key, receipt=receipt)
        if i % 10 == 0:
            expected[name] = ("unknown->unknown", "unavailable", None)
            continue
        statement = {
            "_type": "https://in-toto.io/Statement/v1",
            "subject": [{"name": name, "digest": {"sha256": digest}}],
            "predicateType": "https://example.org/evidence/test-counts/v2",
            "predicate": {"passed": 12 - i % 2, "failed": 0},
        }
        raw = json.dumps(statement).encode()
        msg = b"DSSEv1 %d %s %d %s" % (len(MIME), MIME, len(raw), raw)
        envelope = dict(
            payloadType=MIME.decode(),
            payload=b64encode(raw).decode(),
            signatures=[dict(sig=b64encode(signer.sign(msg)).decode())],
        )
        data = json.dumps(envelope).encode()
        (root / receipt).write_bytes(data)
        expected[name] = (
            "pass->fail" if i % 2 else "pass->pass",
            "evaluated",
            sha256(data).hexdigest(),
        )
    path = root / "roster.json"
    path.write_text(json.dumps(roster))
    return path, expected


def valid(report, expected):
    rows = report["rows"]
    actual = {
        r["name"]: (
            r["previous"] + "->" + r["proposed"],
            r["previous_basis"],
            r["receipt_sha256"],
        )
        for r in rows
    }
    return (
        len(rows) == len(expected)
        and actual == expected
        and all(r["previous_basis"] == r["proposed_basis"] for r in rows)
        and report["transitions"] == Counter(item[0] for item in expected.values())
    )


def run(cli, size, repetitions):
    with TemporaryDirectory() as tmp:
        roster, expected = fixtures(Path(tmp), size)
        command = [
            sys.executable,
            "-B",
            HERE.parents[1] / "openclausespec/impact.py",
            "diff",
            POLICY / "suite.yaml",
            POLICY / "twelve.yaml",
            "--verifier",
            cli,
            "--roster",
            roster,
        ]
        times = []
        for _ in range(repetitions):
            start = perf_counter()
            raw = subprocess.check_output(command)
            times.append((perf_counter() - start) * 1000)
            report = json.loads(raw)["replay"]
            if not valid(report, expected):
                raise ValueError(
                    f"unexpected replay for {size} subjects: {report['transitions']}"
                )
    return report, expected, times


def controls(cli):
    report, expected, _ = run(cli, 10, 1)
    rows = report["rows"]
    swapped = [dict(row) for row in rows]
    names = {r["name"]: r for r in swapped}
    a, b = names["repo-1"], names["repo-2"]
    a["name"], b["name"] = b["name"], a["name"]
    return dict(
        benchmarkSha256=sha256(Path(__file__).read_bytes()).hexdigest(),
        complete=valid(report, expected),
        omission=valid(dict(report, rows=rows[:-1]), expected),
        swapped=valid(dict(report, rows=swapped), expected),
        missingDigest=valid(
            dict(report, rows=[dict(r, receipt_sha256=None) for r in rows]), expected
        ),
        wrongBasis=valid(
            dict(
                report, rows=[dict(r, proposed_basis="invalid_signature") for r in rows]
            ),
            expected,
        ),
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("verifier")
    parser.add_argument("--controls", action="store_true")
    args = parser.parse_args()
    if args.controls:
        print(json.dumps(controls(args.verifier), indent=2))
    else:
        for size in (100, 1000, 5000):
            report, _, times = run(args.verifier, size, 3)
            print(
                json.dumps(
                    dict(
                        subjects=size,
                        milliseconds=times,
                        median_ms=median(times),
                        transitions=report["transitions"],
                    )
                ),
                flush=True,
            )
