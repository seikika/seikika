"""Exercise the signed handoff with real CLI commands and disposable keys."""
from datetime import datetime, timezone, timedelta
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from types import SimpleNamespace

import review
from review import CLI


def run(*args, expected=0):
    p = subprocess.run([sys.executable, "-B", Path(__file__).with_name("review.py"), *args],
                       capture_output=True, text=True)
    if p.returncode != expected:
        raise AssertionError((args, p.stdout, p.stderr))
    return p.stdout.strip()


def write(path, data):
    path.write_text(json.dumps(data))


def trial(root):
    artifact, roster, plan = (root / f for f in ("panel", "roster", "request"))
    artifact.write_text("Mobile, 19:47, saved summary")
    roles = ("design", "writing")
    entries = {}
    keys = {}
    for role in roles:
        keys[role] = root / (role + ".pk8")
        public = subprocess.check_output([CLI, "keygen", keys[role]], text=True).strip()
        entries[role] = {"reviewer": "agent-" + role, "key": public}
    write(roster, entries)
    today = datetime.now(timezone.utc).date()
    args = ["request", artifact, plan, roster, "--decision", "publish", "--context", "en, mobile, 390px", "--expires"]
    run(*args, str(today), expected=3)
    tomorrow = str(today + timedelta(days=1))
    for key in ["reviewer", "key"]:
        write(roster, dict(entries, writing={**entries["writing"], key: entries["design"][key]}))
        run(*args, tomorrow, expected=3)
    write(roster, entries)
    pin = run(*args, tomorrow)
    common = [artifact, plan, root, "--pin", pin]

    def check(status):
        code = {"pass": 0, "fail": 1, "unknown": 2}[status]
        result = json.loads(run("assess", *common, expected=code))
        if result["status"] != status or len(result["rows"]) != 2:
            raise AssertionError(result)
        return result["rows"]

    def sign(role, decision):
        write(root / (role + ".json"), dict(decision=decision, evidence="19:47 UTC",
              rationale="The timestamp qualifies this count.", next="Recheck after a locale change."))
        run("sign", *common, "--role", role, "--key", keys[role])

    check("unknown")
    sign("design", "object")
    check("fail")
    receipt = root / "design.dsse"
    objection = receipt.read_bytes()
    receipt.unlink()
    sign("design", "unsure")
    sign("writing", "accept")
    check("unknown")
    receipt.unlink()
    sign("design", "accept")
    check("pass")
    note = root / "design.json"
    original = note.read_bytes()
    note.write_bytes(original + b" ")
    check("unknown")
    note.write_text('{"decision":"accept","decision":"object"}')
    check("unknown")
    note.write_bytes(original)
    receipt.write_bytes((root / "writing.dsse").read_bytes())
    check("unknown")
    receipt.write_bytes(objection)
    check("unknown")
    receipt.unlink()
    run("sign", *common, "--role", "design", "--key", keys["writing"], expected=3)
    # Simulate a request edit after the operator pin was checked. The signed
    # profile must still be the original, independently approved bytes.
    approved = plan.read_bytes()
    write(plan, dict(json.loads(approved), decision="different decision"))
    review.sign(SimpleNamespace(role="design", folder=root, key=keys["design"],
                                artifact=artifact, request=plan), json.loads(approved), approved)
    plan.write_bytes(approved)
    check("pass")
    artifact.write_text("New team")
    run("assess", *common, expected=3)
    artifact.write_text("Mobile, 19:47, saved summary")
    old = plan.read_bytes()
    plan.unlink()
    new_pin = run(*args, tomorrow)
    run("assess", *common, expected=3)
    common[-1] = new_pin
    check("unknown")
    plan.write_bytes(old)
    common[-1] = pin
    receipt.unlink()
    sign("design", "object")
    rows = check("fail")
    if [r["status"] for r in rows] != ["fail", "pass"]:
        raise AssertionError(rows)
    (root / "writing.json").unlink()
    check("fail")
    print("Review scenarios passed, including dissent, expiry, missing, invalid and replayed records")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        trial(Path(directory))
