"""Replay the same fleet evidence through a native CI check and Seikika."""

import argparse
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
EXAMPLE = HERE.parents[2] / "examples/gitlab-fleet-ci"
TARGET = "project:103"
PASS = {"project:101": "pass", "project:102": "pass"}


def run(*args):
    result = subprocess.run(args, capture_output=True, text=True)
    if result.returncode not in (0, 1):
        raise RuntimeError(
            f"{args[0]} returned {result.returncode}: {result.stderr or result.stdout}"
        )
    return result


def write(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n")


def check_inventory(command, portal, folder, subjects, missing, baseline):
    standard = portal / "standard.yaml"
    original = standard.read_text()
    standard.write_text(
        original.replace(
            "  - name: ci-config",
            "  - name: ci-config\n    expectedInventory: inventory.json",
        )
    )
    try:
        write(portal / "inventory.json", {"subjects": subjects})
        verdict = folder / "inventory-verdict.json"
        outcome = run(
            *command, "--baseline", baseline, "--fail-on-unknown", "--verdict", verdict
        )
        receipt = json.loads(verdict.read_text())
        coverage = receipt["coverage"]["ci-config"]
        assert coverage["missing"] == missing, coverage
        assert coverage["expected"] == len(subjects), coverage
        assert coverage["status"] == ("incomplete" if missing else "complete"), coverage
        if missing:
            assert outcome.returncode == 1 and receipt["result"] == "incomplete", (
                receipt
            )
        return outcome.returncode
    finally:
        standard.write_text(original)


def replay(cli, out, inventory=False):
    portal = out / "portal"
    shutil.copytree(EXAMPLE, portal)
    fixture = portal / "fixtures/gitlab.ndjson"
    records = [json.loads(line) for line in fixture.read_text().splitlines()]
    base = json.loads((HERE / "roster.json").read_text())
    planned = json.loads(
        subprocess.check_output(
            ["jq", "-f", HERE / "planned-projects.jq", HERE / "plan.json"]
        )
    )
    assert planned == sorted(base["projects"]), planned
    for record in records:
        record["data"]["ciLint"] = dict(records[0]["data"]["ciLint"])
    rows = []
    cases = [
        ("complete", "pass"),
        ("omitted", "missing"),
        ("unknown", "unknown"),
        ("stale", "stale"),
        ("skipped", "skipped"),
        ("excepted", "excepted"),
        ("expired", "fail"),
        ("exception-with-omission", "missing"),
        ("exception-wrong-subject", "fail"),
        ("transferred", None),
        ("substituted", "missing"),
    ]
    for name, target in cases:
        folder = out / name
        folder.mkdir()
        inputs = json.loads(json.dumps(records))
        policy = json.loads(json.dumps(base))
        expected = dict(PASS)
        if target:
            expected[TARGET] = target
        lint = inputs[-1]["data"]["ciLint"]
        if name in (
            "excepted",
            "expired",
            "exception-with-omission",
            "exception-wrong-subject",
        ):
            lint["valid"] = False
            pid = "project:101" if name == "exception-wrong-subject" else TARGET
            policy["allowInvalidUntil"] = {
                pid: {
                    "revision": policy["projects"][pid],
                    "decision": "fixture/operator-approval-17",
                    "until": "2000-01-01" if name == "expired" else "2099-12-31",
                }
            }
        if name in ("omitted", "transferred", "exception-with-omission"):
            inputs.pop()
        if name == "unknown":
            lint.update(valid=None, revision=None, diagnostics=["branch unavailable"])
        if name == "stale":
            lint["revision"] = "b" * 40
        if name == "skipped":
            inputs.clear()
            expected = dict.fromkeys(base["projects"], "skipped")
        if name == "transferred":
            policy = json.loads((HERE / "roster-after-transfer.json").read_text())
        if name == "substituted":
            inputs[-1]["data"]["id"] = 104
            inputs[-1]["externalId"] = "gitlab:project/104"
            expected["project:104"] = "unexpected"
        fixture.write_text("".join(json.dumps(r) + "\n" for r in inputs))
        raw = folder / "observations.ndjson"
        shutil.copyfile(fixture, raw)
        roster = folder / "roster.json"
        write(roster, policy)
        # Use the ordinary report and ratchet on identical source inputs.
        mode = ["--skip", "gitlab"] if name == "skipped" else ["--fixtures"]
        command = [cli, "report", portal, *mode]
        subprocess.run([*command, "-o", "web", "--out", folder], check=True)
        baseline = out / "baseline.json"
        if name == "complete":
            subprocess.run(
                [*command, "--baseline", baseline, "--update"],
                check=True,
                capture_output=True,
            )
        default = run(*command, "--baseline", baseline, "--fail-on-unknown")
        (folder / "ratchet.txt").write_text(default.stdout + default.stderr)
        report = folder / "report.json"
        gate = run(
            "python3",
            EXAMPLE / "coverage.py",
            roster,
            report,
            *(["--skipped"] if name == "skipped" else []),
        )
        verdict = json.loads(gate.stdout)
        write(folder / "verdict.json", verdict)
        native_command = [
            "jq",
            "-s",
            "-f",
            HERE / "native.jq",
            "--slurpfile",
            "roster",
            roster,
            "--arg",
            "today",
            datetime.now(timezone.utc).date().isoformat(),
            "--argjson",
            "skipped",
            json.dumps(name == "skipped"),
            raw,
        ]
        native = json.loads(subprocess.check_output(native_command))
        if name == "excepted":
            # Exercise the decision entry points with an invalid policy, including
            # the vacuous success of an empty roster over an empty observation set.
            for defect in ("empty", "missing-decision", "invalid-expiry"):
                invalid = json.loads(json.dumps(policy))
                check_raw = raw
                if defect == "empty":
                    invalid["projects"] = {}
                    invalid.pop("allowInvalidUntil")
                    check_raw = folder / "empty.ndjson"
                    check_raw.write_text("")
                elif defect == "missing-decision":
                    del invalid["allowInvalidUntil"][TARGET]["decision"]
                else:
                    invalid["allowInvalidUntil"][TARGET]["until"] = "2026-02-31"
                broken = folder / f"{defect}-roster.json"
                write(broken, invalid)
                reject = [
                    broken if arg == roster else arg for arg in native_command[:-1]
                ]
                assert (
                    subprocess.run([*reject, check_raw], capture_output=True).returncode
                    != 0
                ), defect
                assert (
                    subprocess.run(
                        ["python3", EXAMPLE / "coverage.py", broken, report],
                        capture_output=True,
                    ).returncode
                    == 2
                ), defect
        write(folder / "native.json", native)
        native_gate = run(
            "jq",
            "-e",
            'all(.[]; . == "pass" or . == "excepted")',
            folder / "native.json",
        )
        actual = {pid: row["outcome"] for pid, row in verdict["subjects"].items()}
        passed = all(value in ("pass", "excepted") for value in expected.values())
        if name in ("complete", "omitted"):
            reported = json.loads(report.read_text())["scores"]["ci-config"]
            absent = set(planned) - reported.keys()
            assert absent == ({TARGET} if name == "omitted" else set()), absent
        assert actual == expected == native, (name, expected, native, actual)
        assert verdict["passed"] == passed, name
        assert gate.returncode == native_gate.returncode == int(not passed), name
        assert (
            verdict["reportSha256"] == hashlib.sha256(report.read_bytes()).hexdigest()
        )
        if name == "excepted":
            assert verdict["subjects"][TARGET]["observed"] == "fail"
        rows.append(
            {
                "case": name,
                "ratchetExit": default.returncode,
                "coverageExit": gate.returncode,
                "nativeExit": native_gate.returncode,
                "subjects": actual,
            }
        )
        if inventory:
            subjects = sorted(policy["projects"]) if name == "transferred" else planned
            missing = sorted(
                pid for pid in subjects if expected[pid] in ("missing", "skipped")
            )
            code = check_inventory(command, portal, folder, subjects, missing, baseline)
            assert code == (1 if missing else default.returncode), (name, code)
    write(out / "results.json", rows)
    return rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seikika", default="seikika")
    parser.add_argument(
        "--out", type=Path, help="new directory for raw inputs, reports and verdicts"
    )
    parser.add_argument(
        "--inventory",
        action="store_true",
        help="also exercise the built-in expectedInventory gate",
    )
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        dest = args.out or Path(tmp) / "replay"
        dest.mkdir()
        print(json.dumps(replay(args.seikika, dest, args.inventory), indent=2))
