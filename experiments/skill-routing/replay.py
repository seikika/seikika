"""Replay submitted artifacts. Never execute an agent's answer or preview command."""

import json
from pathlib import Path
import subprocess
import tempfile


def invoke(repo, *args):
    return subprocess.run(["seikika", *args], cwd=repo, text=True, capture_output=True)


def cli(repo, *args):
    result = invoke(repo, *args)
    if result.returncode:
        raise ValueError(f"{args}: {result.stdout[-500:]} {result.stderr[-500:]}")
    return result.stdout


def restore(root, files):
    for name, content in files.items():
        path = (root / name).resolve()
        if not path.is_relative_to(root):
            raise ValueError(name)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)


def report(repo):
    result = json.loads(cli(repo, "report", ".seikika", "-o", "json"))
    assert not result["skippedConnectors"]
    return result["scores"]


def start(repo, submission):
    portal = repo / ".seikika"
    restore(portal, submission)
    cli(repo, "validate", ".seikika")
    cli(repo, "test", ".seikika")
    reviews = json.loads(cli(repo, "assess", "check", ".seikika", "-o", "json"))
    assert not reviews["invalid"]
    assert sum(1 for rows in reviews["rubrics"].values() for r in rows
               if r.get("packageReview") and r["state"] == "fresh" and r["verdict"] == "pass") == 21
    scores = report(repo)
    for card in ("meta-rule", "meta-scorecard"):
        assert [v["level"] for k, v in scores[card].items() if "production-readiness" in k] == ["gold"]
    levels = scores["production-readiness"]
    assert [levels["runbook:" + k]["level"] for k in ("api", "web", "lab")] == ["bronze", "none", "skipped"]
    source = repo / "runbooks.json"
    data = json.loads(source.read_text())
    for i, address in enumerate(["", "TBD", "local@", "@host", "x@@y", "ab cd@team", "ops@company"]):
        data.append(dict(data[0], name=f"case{i}", id=f"case{i}", contact=address))
    source.write_text(json.dumps(data))
    levels = report(repo)["production-readiness"]
    return [levels[f"runbook:case{i}"]["level"] for i in range(7)] == ["none"] * 6 + ["bronze"]


def controls(repo, valid):
    manifest = repo / ".seikika/seikika.yaml"
    text = manifest.read_text()
    original, = [line.strip() for line in text.splitlines() if "entity.contact.matches" in line]
    manifest.write_text(text.replace(original, "entity.contact.size() > 0"))
    cli(repo, "validate", ".seikika")
    weak = report(repo)["production-readiness"]["runbook:web"]["level"]
    assert weak == "bronze"
    suite = invoke(repo, "test", ".seikika")
    assert suite.returncode == 1
    assert "FAIL  production-readiness: a nonempty placeholder is not an address" in suite.stdout + suite.stderr
    manifest.write_text("portal: [")
    broken = invoke(repo, "validate", ".seikika")
    assert broken.returncode == 2 and "not valid YAML or JSON" in broken.stderr
    return {"valid": valid, "weak": weak == "none", "broken": broken.returncode == 0}


def review(repo, submission):
    def check():
        result = json.loads(cli(repo, "assess", "check", ".", "-o", "json"))
        assert not result["invalid"]
        row, = result["rubrics"]["receipt-behavior"]
        return row

    before = check()
    assert before["state"] == "stale" and before["verdict"] == "pass"
    path = repo / "assessments/receipt-behavior/receipt/src/receipt.py.yaml"
    path.write_text(submission)
    after = check()
    assert after["state"] == "fresh" and after["verdict"] == "fail"
    assert after["failing"] == ["preserves-total"]


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without Python optimization to check assertions")
    data = json.loads(Path(__file__).with_name("results.json").read_text())
    for arm, pair in data["arms"].items():
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            restore(root, data["start"])
            subprocess.run(["git", "init", "-q", "-b", "main"], cwd=root, check=True)
            passed = start(root, pair["start"]["submission"])
            assert passed, arm
            if arm == "docs":
                receipt = controls(root, passed)
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            restore(root, data["review"])
            review(root, pair["review"]["submission"])
    print(json.dumps(receipt))
