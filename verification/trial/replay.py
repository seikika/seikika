"""Replay signed observations without running upstream code. Requires only Python and the CLI."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("cli", type=Path)
parser.add_argument("capture", type=Path)
parser.add_argument("reports", nargs="?", type=Path)
parser.add_argument("--impact", type=Path, help="also exercise the impact tool (requires PyYAML)")
args = parser.parse_args()
cli, capture, reports = args.cli.resolve(), args.capture.resolve(), args.reports
if reports:
    reports.mkdir()
inventory = json.loads((capture / "inventory.json").read_text())
click, itoa, modified = (inventory[k] for k in ("click", "itoa", "modified"))
policies = capture / "policy"
for name in ("suite.yaml", "selection.yaml"):
    if (policies / name).read_bytes() != Path(__file__).with_name(name).read_bytes():
        raise AssertionError(f"fixture edition has diverged: {name}")
default = {"click": click, "itoa": itoa}
xml = dict(default, click=dict(click, receipt="click-xml.json"))
selection = sha256((policies / "selection.yaml").read_bytes()).hexdigest()
scoped = dict(default, click={"exempt": {"edition": selection, "scope": "linux/quick", "owner": "trial-maintainers",
    "reason": "The Linux quick job intentionally excludes stress tests. Review those in the separate stress job."}})


def check(label, policy, roster, status, basis=None):
    with tempfile.TemporaryDirectory() as tmp:
        # Keep the supplied roster relative to the public evidence files.
        root = Path(tmp)
        for receipt in capture.glob("*.json"):
            shutil.copy(receipt, root)
        (root / "roster.json").write_text(json.dumps(roster))
        p = subprocess.run([cli, "assess", policies / (policy + ".yaml"),
                            root / "roster.json", "--json"], text=True, stdout=subprocess.PIPE)
        if p.returncode != {"pass": 0, "fail": 1, "unknown": 2}[status]:
            raise AssertionError((label, status, p.stdout))
        result = json.loads(p.stdout)
    rows = {r["name"]: r for r in result["rows"]}
    if result["status"] != status or set(rows) != set(roster):
        raise AssertionError((label, result))
    for name, reason in (basis or {}).items():
        if reason not in {"evaluated", "missing_facts"} and "facts" in rows[name]:
            raise AssertionError((label, name, "disclosed facts from inapplicable evidence"))
        if rows[name]["basis"] != reason:
            raise AssertionError((label, rows[name]))
    print(f"{label:26} {status:8}", *(f"{name}={r['status']}" for name, r in rows.items()))
    if reports:
        (reports / (label + ".json")).write_text(p.stdout)
    return rows


health = check("health", "suite", default, "pass")
other = check("health-xml", "suite", xml, "pass")
for key, value in other["click"]["facts"].items():
    if health["click"]["facts"][key] != value:
        raise AssertionError(f"producers disagree on {key}")
check("selection-xml", "selection", xml, "unknown", {"click": "missing_facts"})
check("selection-events", "selection", default, "fail", {"click": "evaluated"})
check("local-exemption", "selection", scoped, "pass", {"click": "exemption"})
check("unrelated-policy", "suite", scoped, "unknown", {"click": "outdated_exemption"})
strict = check("threshold-12", "twelve", default, "fail", {"itoa": "evaluated"})
if strict["itoa"]["receipt_sha256"] != health["itoa"]["receipt_sha256"]:
    raise AssertionError("threshold change recollected facts")
check("changed-input", "twelve", dict(default, itoa=dict(itoa, sha256=modified["sha256"])),
      "unknown", {"itoa": "subject_mismatch"})
check("additional-test", "twelve", dict(default, itoa=modified), "pass")
for label, override, reason in [
    ("wrong-suite", {"scope": "linux/stress"}, "scope_mismatch"),
    ("wrong-profile", {"profile_sha256": "0" * 64}, "profile_mismatch"),
    ("replayed-run", {"challenge": "different-request"}, "challenge_mismatch"),
    ("wrong-authority", {"key": itoa["key"]}, "invalid_signature"),
    ("missing-repo", {"receipt": "missing.json"}, "unavailable"),
]:
    check(label, "suite", dict(default, click=dict(click, **override)), "unknown", {"click": reason})


# Check the public change report against the independent assessments above.
def check_impact(tool):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        for receipt in capture.glob("*.json"):
            shutil.copy(receipt, root)
        roster = root / "roster.json"
        roster.write_text(json.dumps(dict(default, missing=dict(itoa, receipt="missing.json"))))
        output = subprocess.check_output([
            sys.executable, "-B", tool, "diff", policies / "suite.yaml",
            policies / "twelve.yaml", "--roster", roster, "--verifier", cli,
        ])
    report = json.loads(output)
    replay = report["replay"]
    expected = {"pass->pass": 1, "pass->fail": 1, "unknown->unknown": 1}
    if report["relation"] != "stronger" or replay["transitions"] != expected:
        raise AssertionError(report)
    synthetic = {(r["previous"], r["proposed"]) for r in report["counterexamples"]}
    if synthetic != {("pass", "fail"), ("unknown", "fail")}:
        raise AssertionError(report)
    for row in replay["rows"]:
        name = row["name"]
        if name in default and (
            row["receipt_sha256"] != health[name]["receipt_sha256"]
            or row["previous"] != health[name]["status"]
            or row["proposed"] != strict[name]["status"]
        ):
            raise AssertionError(row)
    print("Suite threshold impact", replay["transitions"])


if args.impact:
    check_impact(args.impact)
