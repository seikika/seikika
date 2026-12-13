"""An example consumer with a single active request. Clock and authorization live here."""

import json
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile

cli = Path(sys.argv[1]).resolve()
clause = Path("standards/tests.yaml").resolve()
adapter = Path("examples/unittest_counts.py").resolve()
subject = Path("examples/python").resolve()


class Request:
    """Single-process, sequential demonstration only. Production needs atomic durable state."""

    def __init__(self, profile, authority, deadline):
        self.challenge = secrets.token_hex(32)
        self.deadline = deadline
        self.authority = authority
        self.used = False
        self.profile = profile
        self.bound = profile.read_bytes()
        self.identity = [
            "--name",
            "pricing",
            "--scope",
            "unit",
            "--challenge",
            self.challenge,
            "--profile",
            profile,
        ]

    def decide(self, receipt, allowed, clock):
        if self.used or self.authority not in allowed or clock() >= self.deadline:
            return "unknown"
        if self.profile.read_bytes() != self.bound:
            return "unknown"
        result = subprocess.run(
            [
                cli,
                "verify",
                clause,
                subject,
                receipt,
                *self.identity,
                "--key",
                self.authority,
                "--json",
            ],
            capture_output=True,
        )
        if result.returncode not in (0, 1) or clock() >= self.deadline:
            return "unknown"
        self.used = True
        return json.loads(result.stdout)["status"]


def expect(actual, wanted):
    if actual != wanted:
        raise AssertionError((actual, wanted))


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    key = root / "key"
    profile = root / "profile"
    profile.write_text("Python " + sys.version + "\nunittest discover, all cases\n")
    issuer = subprocess.check_output([cli, "keygen", key], text=True).strip()
    request = Request(profile, issuer, deadline=10)
    receipt = root / "evidence"
    subprocess.run(
        [
            cli,
            "measure",
            subject,
            *request.identity,
            "--sign",
            key,
            "--save",
            receipt,
            "--",
            sys.executable,
            "-B",
            adapter,
        ],
        check=True,
    )
    allowed = {issuer}
    expect(Request(profile, issuer, 10).decide(receipt, allowed, lambda: 1), "unknown")
    expect(request.decide(receipt, set(), lambda: 1), "unknown")
    expect(request.decide(receipt, allowed, lambda: 10), "unknown")
    expect(request.decide(receipt, allowed, iter([9, 10]).__next__), "unknown")
    expect(request.decide(receipt, allowed, lambda: 1), "pass")
    expect(request.decide(receipt, allowed, lambda: 2), "unknown")
    print(
        "Checked challenge, authority withdrawal, deadline before and after verification, and single consumption"
    )
