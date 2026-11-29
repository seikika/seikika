"""Replay the published docs change with the current CLI in disposable checkouts."""
import argparse
import io
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tarfile
import tempfile
import time
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
BASE, MERGED = "43b322dd", "df5c989d"
PROFILE = ".seikika/writing-skill.json"
INSTALLED = ".agents/skills/write-seikika-docs/SKILL.md"
PAGES = ["agents/reads", "authors/index", "operators/standards", "philosophy/index",
         "philosophy/dissent", "philosophy/agent-trials"]
DOCS = Path("npm/site/src/content/docs")


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def run_replay(directory, binaries):
    checkout = directory / "docs"
    checkout.mkdir()
    archive = subprocess.check_output(["git", "archive", BASE], cwd=ROOT)
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        tar.extractall(checkout, filter="data")
    # Reproduce the original six structural checks even after the live writing portal evolves.
    intervention = subprocess.check_output(
        ["git", "archive", "310886cf", PROFILE, ".seikika/writing"], cwd=ROOT)
    with tarfile.open(fileobj=io.BytesIO(intervention)) as tar:
        tar.extractall(checkout, filter="data")
    env = dict(os.environ, SEIKIKA_CONNECTORS_DIR=str(binaries))
    calls = []

    def cli(*args, expected=0):
        start = time.monotonic()
        result = subprocess.run([binaries / "seikika", *args], cwd=checkout, env=env,
                                capture_output=True, text=True)
        calls.append({"args": args, "exit": result.returncode,
                      "seconds": round(time.monotonic() - start, 3)})
        require(result.returncode == expected, f"{args}: {result.stdout} {result.stderr}")
        return result.stdout

    def score(page, expected=0):
        result = json.loads(cli("skills", "check", PROFILE, f"site-page:{DOCS}/{page}.md",
                                expected=expected))
        require(result["manualReview"]["status"] == "requires-review", "premature approval")
        return result

    version = cli("--version").strip()
    cli("skills", "compile", PROFILE, "--out-dir", ".agents/skills")
    cli("skills", "compile", PROFILE, "--check", INSTALLED)
    before = {page: score(page)["rules"] for page in PAGES[:4]}
    delta = subprocess.check_output(["git", "diff", BASE, MERGED, "--", str(DOCS)], cwd=ROOT)
    subprocess.run(["git", "apply", "-"], input=delta, cwd=checkout, check=True)
    operator = checkout / DOCS / "operators/standards.md"
    published = operator.read_text()
    operator.write_text(published + "\n[Unavailable procedure](/missing-writing-replay/)\n")
    failure = score("operators/standards", 1)["findings"]
    require(len(failure) == 1 and failure[0]["rule"] == "links-resolve"
            and "missing-writing-replay" in str(failure[0]["evidence"]), str(failure))
    operator.write_text(published)
    after = {page: score(page)["rules"] for page in PAGES}
    baseline = json.loads(subprocess.check_output(["git", "show", MERGED + ":.seikika/results.json"],
                                                 cwd=ROOT))
    for page, rules in after.items():
        entity = f"site-page:{DOCS}/{page}.md"
        require(len(rules) == 6 and set(rules.values()) == {"pass"}, str(rules))
        require(baseline["results"]["maintainer-site"][entity]["level"] == "gold", entity)
    card = checkout / ".seikika/standards/site.yaml"
    card.write_text(card.read_text().replace("entity.title.size() >= 3", "entity.title.size() >= 5"))
    cli("skills", "compile", PROFILE, "--check", INSTALLED, expected=1)
    cli("skills", "check", PROFILE, "site-page:missing", expected=2)
    # Exercise the literal published commands inside the existing independent-role fixture.
    sys.path.insert(0, str(ROOT / "experiments/rebellion-ab"))
    import smoke
    block = published.split("```sh\n# Steward account", 1)[1].split("```", 1)[0]
    commands = [shlex.split(line)[1:] for line in block.replace("\\\n", " ").splitlines()
                if line.startswith("seikika ")]
    require(len(commands) == 4, "expected two show/respond pairs")
    receipts = []
    original = smoke.respond

    def respond(run, state, action, reason):
        if action not in {"correct", "verify"}:
            return original(run, state, action, reason)
        offset = 0 if action == "correct" else 2
        case_id = state["caseId"]
        show = [case_id if word == "CASE" else word for word in commands[offset]]
        view = json.loads(smoke.cli(run, *show))
        substitutions = {"HEAD": view["case"]["head"], "CASE": case_id}
        args = [substitutions.get(word, word) for word in commands[offset + 1]]
        require(args[3] == action, "unexpected example action")
        response = json.loads(smoke.cli(run, *args))
        receipts.append({"commands": commands[offset:offset + 2], "action": action,
                         "result": "accepted"})
        return response

    with patch.object(smoke, "respond", respond):
        smoke.run_cycle(directory)
    require(len(receipts) == 2, "both published transitions must run")
    return {"version": version, "base": BASE, "merged": MERGED, "before": before,
            "after": after, "negativeControl": failure, "commands": calls,
            "exampleReceipts": receipts}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    start = time.monotonic()
    with tempfile.TemporaryDirectory() as tmp:
        results = run_replay(Path(tmp), ROOT / "target/debug")
    results["elapsedSeconds"] = round(time.monotonic() - start, 2)
    args.output.write_text(json.dumps(results, indent=2) + "\n")
    print(f"Writing replay passed in {results['elapsedSeconds']} seconds.")
