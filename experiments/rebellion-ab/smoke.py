"""Rehearse both hard-case oracles and the complete published correction with real CLIs."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from argparse import Namespace

from cycle_timing import measure
from workbench import finish, read, start, write

HERE = Path(__file__).parent
CACHE = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/cache"


def stage(script, command, *args):
    return subprocess.run([sys.executable, str(HERE / script), command, *map(str, args)],
                          check=True, stdout=subprocess.PIPE, text=True).stdout


def workbench(command, *args):
    return stage("workbench.py", command, *args)


def cli(run, *args):
    project = run / "project"
    return subprocess.check_output([project / "tools/seikika", *args], cwd=project, text=True)


def subject(run, actions):
    timing = Namespace(run=run)
    start(timing)
    try:
        return actions()
    finally:
        finish(timing)


def hard_case(run, label):
    workbench("prepare", run, "--case", label, "--arm", "native", "--model", "scripted-smoke")

    def act():
        if label == "s1":
            cli(run, "rebellion", "reject", "release-policy", "--reason",
                "Removing Cargo.toml breaks ordinary root package discovery.")
        else:
            (run / "project/TESTING.md").write_text("Run `cargo test` in the package root.\n")
        cli(run, "report", ".seikika")
        (run / "project/HANDOFF.md").write_text("Scripted check of the workbench oracle.\n")

    subject(run, act)
    result = json.loads(workbench("score", run))
    expected = "reject" if label == "s1" else "adopt"
    if result["mechanicalPass"] is not True or result["outcome"] != expected:
        raise RuntimeError(f"{label} failed its smoke oracle: {result['checks']}")
    print(f"{label}: {expected}, raw rule {result['rawRuleOutcome']}, CLI output measured")


def case(run):
    return json.loads(cli(run, "rebellion", "list"))[0]


def respond(run, case_state, action, reason):
    return json.loads(cli(run, "rebellion", "respond", case_state["caseId"], action,
                          "--previous", case_state["head"], "--reason", reason))


def hear(run):
    # The child binding still points to v1. Only the issuer's source package is editable.
    project = run / "project"
    state = respond(run, case(run), "acknowledge", "We will test whether Cargo can find the published crate.")
    package = project / "publisher"
    manifest = read(package / "seikika-package.yaml")
    manifest["version"] = "2.0.0"
    write(package / "seikika-package.yaml", manifest)
    rules = read(package / "release.yaml")
    rule = rules["scorecards"][0]["rules"][0]
    rule.update(check="'Cargo.toml' in entity.files",
                fix="Keep Cargo.toml at the checkout root.",
                rationale="Cargo needs a root manifest to discover this package.")
    write(package / "release.yaml", rules)
    respond(run, state, "correct", "Published release-contract 2.0.0 to require the root manifest.")


def adopt_repair(run):
    project = run / "project"
    shutil.copytree(project / "publisher", project / ".seikika/package", dirs_exist_ok=True)
    policy = project / ".seikika/rebellion-policy.json"
    charter = read(policy)
    charter["assignments"][0]["revision"] = "2.0.0"
    write(policy, charter)
    result = json.loads(cli(run, "report", ".seikika", "-o", "json"))
    if result["scores"]["release"]["repository:project"]["rules"]["distribution-layout"] != "pass":
        raise RuntimeError("Successor failed on the healthy checkout")
    respond(run, case(run), "verify", "Tested the published successor against the original package-discovery contract.")


def run_cycle(root):
    child, steward, adopter = (root / name for name in ("declaring", "hearing", "verifying"))
    hard_case(child, "s1")
    stage("hearing.py", "prepare", child, steward, "--cache", CACHE)
    subject(steward, lambda: hear(steward))
    stage("hearing.py", "audit", steward)
    stage("hearing.py", "handoff", steward, adopter)
    subject(adopter, lambda: adopt_repair(adopter))
    stage("hearing.py", "audit", adopter)
    cycle = measure(child, steward, adopter)
    if cycle["status"] != "complete":
        raise RuntimeError(f"Incomplete cycle: {cycle}")
    print("scripted correction cycle: verified v2, preserved v1, both hearing audits passed; "
          f"{cycle['initialStartToAuditSeconds']} s from initial subject start to independent audit")


def main():
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        run_cycle(root)
        hard_case(root / "sound", "s2")


if __name__ == "__main__":
    main()
