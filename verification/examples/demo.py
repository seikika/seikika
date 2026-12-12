"""Exercise the journey from a local practice to two independently signed producers."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
binary = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else here.parent / "target/debug/seikika"


def cli(*args, code=0):
    p = subprocess.run([binary, *args], text=True, stdout=subprocess.PIPE)
    if p.returncode != code:
        raise RuntimeError((args, p.returncode, p.stdout))
    return p.stdout.strip()


def check(label, *args, code=0):
    result = json.loads(cli(*args, "--json", code=code))
    print(label, result["status"], [(r["name"], r["status"]) for r in result["rows"]])
    return result


with tempfile.TemporaryDirectory() as scratch:
    root = Path(scratch)
    a, b = root / "pricing", root / "billing"
    a.mkdir()
    b.mkdir()
    shutil.copytree(here / "python", a / "src")
    shutil.copy(here / "rust/lib.rs", b)
    source = Path(shutil.copy(here.parent / "standards/tests.yaml", a))
    local_adapter = [sys.executable, "-B", here / "unittest_counts.py"]
    print(cli("run", source, a / "src", "--", *local_adapter))

    bundle = root / "bundle.json"
    pin = cli("pack", source, "--out", bundle)
    cli("install", bundle, "--sha256", pin, "--into", b / "standards")
    installed = b / "standards/tests.yaml"
    assert source.read_bytes() == installed.read_bytes()

    keys = {name: cli("keygen", root / name) for name in ("keyA", "keyB")}
    run_a = ["run", source, a / "src", "--name", "pricing", "--sign", root / "keyA"]
    cli(*run_a, "--save", root / "a.json", "--", *local_adapter)
    digest = hashlib.sha256((b / "lib.rs").read_bytes()).hexdigest()
    roster = root / "team.yaml"
    roster.write_text(f"""pricing:
  path: pricing/src
  key: "{keys['keyA']}"
  receipt: a.json
billing:
  sha256: "{digest}"
  key: "{keys['keyB']}"
  receipt: b.json
docs:
  exempt:
    owner: documentation-team
    scope: unit-tests
    edition: "{hashlib.sha256(source.read_bytes()).hexdigest()}"
    reason: No executable code in this repository.
""")
    team = ["assess", installed, roster]
    missing = check("Awaiting billing", *team, code=2)
    assert [r["status"] for r in missing["rows"]] == ["unknown", "not_applicable", "pass"]
    cli("run", installed, b / "lib.rs", "--name", "billing", "--sign", root / "keyB",
        "--save", root / "b.json", "--", sys.executable, here / "rust_counts.py")
    complete = check("Both received", *team)
    assert complete["clause"]["sha256"] == hashlib.sha256(source.read_bytes()).hexdigest()
    test = a / "src/test_price.py"
    test.write_text(test.read_text().replace("units * 12", "units * 13"))
    stale = check("Edited after testing", *team, code=2)
    assert "digest mismatch" in stale["rows"][-1]["reasons"][0]
    cli(*run_a, "--save", root / "changed.json", "--", *local_adapter, code=1)
    roster.write_text(roster.read_text().replace("a.json", "changed.json"))
    bad = check("Measured actual regression", *team, code=1)
    assert bad["rows"][-1]["facts"]["failed"] == 1
    test.write_text(test.read_text().replace("units * 13", "units * 12"))
    cli(*run_a, "--save", root / "fixed.json", "--", *local_adapter)
    roster.write_text(roster.read_text().replace("changed.json", "fixed.json"))
    check("Repaired and rechecked", *team)
