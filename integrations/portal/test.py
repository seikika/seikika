"""Exercise both the live portal bridge and its fixture projection, offline."""

from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

import yaml

from project import project

PORTAL = Path(__file__).resolve().parent
ROOT = PORTAL.parents[1]
STANDARDS = ROOT / "verification/standards"
FIXTURE = Path("fixtures/decisions.ndjson")


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def report(directory, *flags):
    data = json.loads(subprocess.check_output(
        ["seikika", "report", ".", "-o", "json", *flags], cwd=directory
    ))
    return data["scores"]["verified-obligation"], data["campaigns"]["verified"]


def check_projection():
    config = yaml.safe_load((PORTAL / "seikika.yaml").read_bytes())
    command = config["connectors"][0]["config"]["jobs"][0]["command"]
    records = subprocess.check_output(command, cwd=PORTAL)
    if records != (PORTAL / FIXTURE).read_bytes():
        raise AssertionError("projection has drifted from the checked-in fixture")
    live, campaign = report(PORTAL)
    offline, replay = report(PORTAL, "--fixtures")
    if live != offline or campaign["entities"] != replay["entities"]:
        raise AssertionError("offline and live results disagree")
    if (campaign["inScope"], campaign["meeting"]) != (3, 1):
        raise AssertionError(campaign)
    actual = {}
    decisions = {}
    for record in records.splitlines():
        data = json.loads(record)["data"]
        decisions[data["verification"]["subject"]] = data["verification"]
        score = live["verification:" + data["id"]]
        actual[data["verification"]["subject"]] = score.get("rules", {}).get("satisfied", score["level"])
    if actual != {"click": "pass", "itoa": "fail", "pending": "unknown", "guide": "skipped"}:
        raise AssertionError(actual)
    assert {row["edition"] for row in decisions.values()} == {command[-2]}
    assert len({row["guidance"] for row in decisions.values()}) == 4
    assert decisions["itoa"]["observed"][0] == "11 passed"
    assert "Check test discovery and selection" in decisions["itoa"]["guidance"]
    assert "31,000 deselected" in decisions["click"]["observed"]
    assert decisions["guide"]["exemptionOwner"] == "docs"
    assert decisions["pending"]["reasons"] == ["Evidence unavailable"]
    for name in ("pending", "guide"):
        assert not {"observed", "receiptDigest", "met"}.intersection(decisions[name])
    for index in (-1, -2):
        mismatch = command.copy()
        mismatch[index] = "0" * 64
        attempt = subprocess.run(mismatch, cwd=PORTAL, capture_output=True)
        if not attempt.returncode or attempt.stdout or b"mismatch" not in attempt.stderr:
            raise AssertionError(attempt)
    print("Live and fixture scores agree, 1/3 in scope met the rule. Both bad pins aborted.")


def check_governance(tmp):
    # This disposable issuer is local to this test. The policy pin is independently reviewed.
    key = tmp / "issuer.pk8"
    public = subprocess.check_output(["seikika-verify", "keygen", key], text=True).strip()
    probe, vectors = tmp / "reference.py", tmp / "vectors.json"
    shutil.copy(ROOT / "openclausespec/reference.py", probe)
    shutil.copy(STANDARDS / vectors.name, vectors)
    scope = f"examples:{digest(probe)}:{digest(vectors)}"
    roster = {}
    for path in sorted(STANDARDS.glob("*.yaml")):
        receipt = tmp / (path.name + ".json")
        subprocess.run(["seikika-verify", "measure", path, "--name", path.stem, "--scope", scope,
                        "--sign", key, "--save", receipt, "--", sys.executable, "-B", probe, path],
                       check=True, stdout=subprocess.DEVNULL)
        roster[path.stem] = dict(path=str(path), key=public, scope=scope, receipt=receipt.name)
    inventory = (STANDARDS / "inventory.tsv").read_text().splitlines()[1:]
    if (set(roster) != {line.split("\t")[0] for line in inventory} or "behavior" not in roster
            or scope != f"examples:{digest(probe)}:{digest(vectors)}"):
        raise AssertionError("governance inventory or probe changed")
    path = tmp / "roster.json"
    path.write_text(json.dumps(roster))
    policy = STANDARDS / "behavior.yaml"
    edition = policy.with_suffix(".sha256").read_text().strip()
    records = project(policy, path, edition, digest(path))
    shutil.copy(PORTAL / "seikika.yaml", tmp)
    (tmp / FIXTURE).parent.mkdir()
    (tmp / FIXTURE).write_text(records)
    scores, campaign = report(tmp, "--fixtures")
    if (len(scores), campaign["inScope"], campaign["meeting"]) != (len(roster),) * 3:
        raise AssertionError(campaign)
    print(f"All {len(scores)} signed clause behavior results passed in the portal, including behavior itself.")


if __name__ == "__main__":
    check_projection()
    with TemporaryDirectory() as directory:
        check_governance(Path(directory))
