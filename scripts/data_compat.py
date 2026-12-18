"""Exchange v1 files between verified release binaries and a checkout build.

Supply the three seikika executables explicitly after verifying their provenance.
The matrix writes only disposable fixtures and requires no external connectors.
"""

import argparse
import hashlib
import json
import subprocess
import sys
import tempfile
import time
import uuid
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "examples" / "portable-observations"))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "examples" / "portable-datasets"))

import demo
import prepare
from v1 import digest, inspect, produce

SKIP = ("--skip", "seikika,seikika-assessments")
STATE = ("--input-state", "git:abc")


def check_clis(packet, dataset, candidate):
    """A development build can have the same version label as a retained release."""
    check_builds(candidate, [(packet, "0.13.0"), (dataset, "0.14.0")])


def check_builds(candidate, releases):
    seen = set()
    for cli, expected in [*releases, (candidate, None)]:
        with cli.open("rb") as binary:
            sha = hashlib.file_digest(binary, "sha256").hexdigest()
        if sha in seen:
            raise ValueError(f"expected distinct executable bytes, found duplicate {cli}")
        seen.add(sha)
        version = subprocess.check_output([cli, "--version"], text=True, env={}, timeout=10).strip()
        if expected and version != f"seikika {expected}":
            raise ValueError(f"expected seikika {expected}, got {version} at {cli}")
        print(f"{cli} {version} sha256={sha}", flush=True)
    help_text = subprocess.check_output([candidate, "report", "--help"], text=True, env={}, timeout=10)
    if "--input-workers" not in help_text.split():
        raise ValueError("expected a candidate with --input-workers")


def report(cli, root, *args, refusal=None):
    result = subprocess.run(
        [cli, "report", ".", "-o", "json", *args],
        cwd=root,
        env={"SEIKIKA_CONNECTORS_DIR": str(root / "unavailable")},
        capture_output=True,
        text=True,
        timeout=30,
    )
    if refusal:
        if result.returncode != 2 or result.stdout or refusal not in result.stderr:
            raise AssertionError(f"expected refusal {refusal!r} before scoring, got {result}")
        return
    if result.returncode:
        raise AssertionError(f"report failed: {result}")
    return {key: score["rules"] for key, score in json.loads(result.stdout)["scores"]["quality"].items()}


def equal(actual, expected):
    if actual != expected:
        raise AssertionError(f"expected {expected!r}, got {actual!r}")


def replay(out, pin, state="git:abc"):
    return ("--dataset", out, "--inputs-sha256", pin, "--max-input-age", "3600", "--input-state", state)


def services(scores):
    return {key: {"critical": verdict} for key, verdict in scores.items()}


def retained(reader):
    """Run the two historical vectors as written, with no other CLI on PATH."""
    with tempfile.TemporaryDirectory() as scratch:
        (Path(scratch) / "seikika").symlink_to(reader)
        subprocess.run(
            [
                sys.executable,
                "-B",
                demo.__file__,
                "Interchange.test_original_bytes",
                "Interchange.test_original_snapshot",
            ],
            env={"PATH": scratch},
            check=True,
            timeout=120,
        )


def snapshots(root, writer, reader):
    """Compare a complete export with independent SQLite and the other CLI."""
    (root / "seikika.yaml").write_text(demo.PORTAL)
    fixtures = root / "fixtures"
    fixtures.mkdir()
    (fixtures / "inventory.ndjson").write_bytes(demo.ORIGINAL_ROW)
    native = dict(entity="service:api", field="team", value="group:ops", revision=3)
    (fixtures / "native.json").write_text(json.dumps([native]))
    out = root / "export"
    scores = report(
        writer,
        root,
        *STATE,
        "--fixtures",
        "--export-dataset",
        out,
        "--dataset-id",
        uuid.uuid4().hex,
        "--dataset-scope",
        "acme",
        "--dataset-issuer",
        "ci",
    )
    equal(scores, services({"service:api": "pass"}))
    # The reader must recover the inventory from the export alone.
    fixtures.rename(root / "disconnected")
    path = out / "dataset.json"
    pin = digest(path.read_bytes())
    equal(services(demo.query(inspect(out, pin, full=True))), scores)
    equal(report(reader, root, "--fixtures", *replay(out, pin)), scores)
    report(reader, root, "--fixtures", *replay(out, pin, "git:moved"), refusal="dataset source state differs")
    equal(digest(path.read_bytes()), pin)


def extensions(root, readers):
    """A required dependency must stop a read even with a fresh, correct pin."""
    (root / "seikika.yaml").write_text(demo.PORTAL)
    out = root / "python"
    pin = produce(out, extensions={"future": {"display": [None, "β", 2**63]}})
    expected = services({"service:api": "pass", "service:worker": "fail"})
    equal(services(demo.query(inspect(out, pin))), expected)
    manifest = out / "dataset.json"
    original = manifest.read_bytes()
    for cli in readers:
        equal(report(cli, root, *SKIP, *replay(out, pin)), expected)
        equal(digest(manifest.read_bytes()), pin)
    required = dict(json.loads(original), id=uuid.uuid4().hex, requires=["future"])
    encoded = json.dumps(required).encode()
    manifest.write_bytes(encoded)
    for cli in readers:
        report(
            cli, root, *SKIP, *replay(out, digest(encoded)), refusal="unsupported required dataset extension"
        )
    # Recover the authorized representation with its own identity and original pin.
    manifest.write_bytes(original)
    for cli in readers:
        equal(report(cli, root, *SKIP, *replay(out, pin)), expected)


def packet_plan(root, required):
    bundle = root / "packets"
    examples = Path(prepare.__file__).parent
    (root / "seikika.yaml").write_bytes((examples / "seikika.yaml").read_bytes())
    now = int(time.time())
    prepare.prepare(
        argparse.Namespace(
            inputs=examples,
            output=bundle,
            revision="rev",
            attempt=uuid.uuid4().hex,
            coverage_time=now,
            coverage_exit=0,
            ruff_target="app.py",
            ruff_time=now,
            ruff_exit=0,
        )
    )
    plan = bundle / "plan.json"
    doc = json.loads(plan.read_bytes())
    # Exercise byte preservation, including unknown optional fields and whitespace.
    originals = {}
    for source in doc["sources"]:
        packet = json.loads((bundle / (source["sha256"] + ".json")).read_bytes())
        packet["id"] = uuid.uuid4().hex
        packet["extensions"]["future"] = {"label": "display only"}
        packet["requires"] = ["future"] if required else []
        body = (json.dumps(packet, indent=2) + "\n").encode()
        source["sha256"] = digest(body)
        name = source["sha256"] + ".json"
        originals[name] = body
        (bundle / name).write_bytes(body)
    plan.write_bytes(json.dumps(doc).encode())
    return plan, originals


def refuse_unknown_packets(root, readers):
    plan, _ = packet_plan(root, required=True)
    for cli in readers:
        report(
            cli,
            root,
            *SKIP,
            "--observations",
            plan,
            "--observations-sha256",
            digest(plan.read_bytes()),
            "--observation-state",
            "tree:rev",
            refusal="unsupported required observation",
        )


def packets(root, legacy, writer, reader):
    """The packet reader never sees dataset flags, including during rollback."""
    plan, originals = packet_plan(root, required=False)
    trusted = plan.read_bytes()
    args = (*SKIP, "--observations-sha256", digest(trusted), "--observation-state", "tree:rev")
    expected = {"file:app.py": {"covered": "pass", "clean": "pass"}}
    equal(report(legacy, root, *args, "--observations", plan), expected)
    out = root / "export"
    result = report(
        writer,
        root,
        *SKIP,
        "--dataset-plan",
        plan,
        "--input-state",
        "tree:rev",
        "--export-dataset",
        out,
        "--dataset-id",
        uuid.uuid4().hex,
        "--dataset-scope",
        "team",
        "--dataset-issuer",
        "ci",
    )
    equal(result, expected)
    for name, body in originals.items():
        equal((out / name).read_bytes(), body)
        (plan.parent / name).unlink()
    pin = digest((out / "dataset.json").read_bytes())
    equal(report(reader, root, *SKIP, "--dataset-plan", plan, *replay(out, pin, "tree:rev")), expected)
    # Keep the controller plan outside the export. Return only the exact
    # verified packets, then have the older reader apply its original pin.
    for name in originals:
        (out / name).rename(plan.parent / name)
    equal(report(legacy, root, *args, "--observations", plan), expected)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("observation-cli", "dataset-cli", "candidate"):
        parser.add_argument("--" + flag, required=True, type=Path, metavar="FILE")
    args = parser.parse_args()
    legacy, previous, current = (
        p.resolve(strict=True) for p in (args.observation_cli, args.dataset_cli, args.candidate)
    )
    check_clis(legacy, previous, current)
    exchange(legacy, previous, current)


def exchange(legacy, previous, current):
    """An adjacent release can read both its own packets and its datasets."""
    with tempfile.TemporaryDirectory() as scratch:
        refuse_unknown_packets(Path(scratch), dict.fromkeys((legacy, previous, current)))
    print("PASS all readers reject unknown required packet features")
    for writer, reader in [(previous, current), (current, previous)]:
        retained(reader)
        with tempfile.TemporaryDirectory() as scratch:
            snapshots(Path(scratch), writer, reader)
        with tempfile.TemporaryDirectory() as scratch:
            packets(Path(scratch), legacy, writer, reader)
        print(f"PASS {writer} to {reader}, full snapshot and packet relay through {legacy}")
    with tempfile.TemporaryDirectory() as scratch:
        extensions(Path(scratch), (current, previous))
    print("PASS Python extension, required feature refusal and rollback")


if __name__ == "__main__":
    main()
