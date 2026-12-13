"""Capture fixture evidence once. Replay with no producer processes or private keys."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import probe

here = Path(__file__).resolve().parent
modules = {
    "clean": ("export const x = 1;", "pass", {"statements": 0}),
    "literal": ('export const x = "debugger";', "pass", {"statements": 0}),
    "nested": ("function f() { debugger; debugger; }", "fail", {"statements": 2}),
    "invalid": ("const x = ;", "unknown", {}),
    "suppressed": (
        "// biome-ignore lint/suspicious/noDebugger: fixture\ndebugger;",
        "unknown",
        {},
    ),
}
pods = {
    "off": (False, "pass", {"automount": False}),
    "on": (True, "fail", {"automount": True}),
    "inherited": (None, "unknown", {}),
    "wrongtype": ("false", "unknown", {}),
}
tools = {"eslint": "debugger", "biome": "debugger", "pod": "token"}


def fixtures(tool):
    if tool != "pod":
        yield from modules.items()
        return
    for name, (value, verdict, facts) in pods.items():
        spec = dict(containers=[dict(name="demo", image="example.invalid/image")])
        if value is not None:
            spec["automountServiceAccountToken"] = value
        yield (
            name,
            (
                json.dumps(
                    dict(
                        apiVersion="v1", kind="Pod", metadata=dict(name=name), spec=spec
                    )
                ),
                verdict,
                facts,
            ),
        )


def cli(*args, exit_code=0):
    p = subprocess.run([binary, *args], text=True, stdout=subprocess.PIPE, timeout=30)
    if p.returncode != exit_code:
        raise RuntimeError((args, p.returncode, p.stdout))
    return p.stdout.strip()


def capture(root, tool, profile, subjects):
    profile.write_text(probe.profile(tool))
    key = root / tool
    issuer = cli("keygen", key)
    receipts = {}
    for name, path in subjects.items():
        receipt = root / f"{tool}-{name}.dsse"
        cli(
            "measure",
            path,
            "--name",
            name,
            "--profile",
            profile,
            "--sign",
            key,
            "--save",
            receipt,
            "--",
            sys.executable,
            "-B",
            here / "probe.py",
            tool,
        )
        receipts[name] = json.loads(receipt.read_bytes())
    return dict(key=issuer, profile=json.loads(profile.read_bytes()), receipts=receipts)


def exercise(root, saved):
    installed, bundle = root / "team", root / "bundle.json"
    pin = cli("pack", here / "debugger.yaml", here / "token.yaml", "--out", bundle)
    if saved is not None and saved["pin"] != pin:
        raise ValueError("changed bundle")
    cli("install", bundle, "--sha256", pin, "--into", installed)
    evidence = dict(pin=pin)
    for tool, slug in tools.items():
        original = here / (slug + ".yaml")
        copy = installed / original.name
        if copy.read_bytes() != original.read_bytes():
            raise ValueError("changed clause")
        paths, expected = {}, {}
        for name, (text, verdict, facts) in fixtures(tool):
            paths[name] = root / (name + (".json" if tool == "pod" else ".js"))
            paths[name].write_text(text)
            expected[name] = (verdict, facts, "evaluated" if facts else "missing_facts")
        profile = root / (tool + ".profile")
        data = saved[tool] if saved is not None else capture(root, tool, profile, paths)
        evidence[tool] = data
        profile.write_text(json.dumps(data["profile"], sort_keys=True))
        roster = {}
        for name, path in paths.items():
            receipt = root / f"{tool}-{name}.json"
            receipt.write_text(json.dumps(data["receipts"][name]))
            roster[name] = dict(
                path=path.name,
                key=data["key"],
                receipt=receipt.name,
                profile_sha256=sha256(profile.read_bytes()).hexdigest(),
            )
        inventory = root / "roster.json"
        inventory.write_text(json.dumps(roster))
        for policy in (original, copy):
            report = json.loads(cli("assess", policy, inventory, "--json", exit_code=1))
            actual = {
                row["name"]: (row["status"], row.get("facts"), row["basis"])
                for row in report["rows"]
            }
            if json.dumps(actual, sort_keys=True) != json.dumps(
                expected, sort_keys=True
            ):
                raise ValueError((tool, actual, expected))
        print(tool, json.dumps(actual, sort_keys=True))
    return evidence


if __name__ == "__main__":
    binary = Path(sys.argv[1]).resolve()
    operation, path = sys.argv[2:]
    with tempfile.TemporaryDirectory() as tmp:
        if operation == "capture":
            result = exercise(Path(tmp), None)
            with Path(path).open("x") as stream:
                print(json.dumps(result, indent=2), file=stream)
        elif operation == "replay":
            saved = json.loads(Path(path).read_bytes())
            if not isinstance(saved, dict):
                raise ValueError("expected a capture")
            exercise(Path(tmp), saved)
        else:
            raise SystemExit("expected capture or replay")
