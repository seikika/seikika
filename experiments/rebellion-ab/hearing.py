#!/usr/bin/env python3
"""Stage and audit an independent source-steward hearing using an actual earlier trial."""
import argparse
from datetime import datetime, timezone
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import tempfile

from workbench import digest, git, install_cargo, read, safe_file

ROOT = Path(__file__).resolve().parents[2]
POLICY = ".seikika/rebellion-policy.json"
PARENT = "organization/seikika.yaml"


def write(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + "\n")


def cli(project, *args):
    result = subprocess.run([str(project / "tools/seikika-bin"), *args], cwd=project,
                            capture_output=True, text=True, env={
                                **os.environ, "PATH": str(project / "tools") + os.pathsep + os.environ["PATH"]})
    if result.returncode:
        raise ValueError(result.stderr or result.stdout)
    return result.stdout


def publish(project):
    with tempfile.TemporaryDirectory() as temporary:
        out = Path(temporary)
        cli(project, "report", ".seikika", "-o", "web", "--out", str(out))
        staged = project / "organization/publications/team.json"
        staged.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(out / "report.json", staged)
        cli(project, "report", "organization", "-o", "web", "--out", str(out))
        dest = project / "organization/composed.json"
        shutil.copy2(out / "report.json", dest)
        return read(dest)


def plain_inputs(root):
    # This controlled itoa fixture contains plain files. A subject may have
    # introduced symlinks; skip only directories that are never staged.
    for directory, children, filenames in os.walk(root):
        for name in [*children, *filenames]:
            if (Path(directory) / name).is_symlink():
                raise ValueError("Symlink in submitted hearing fixture")
        children[:] = [c for c in children if c not in {"target", "__pycache__"}]


def reset_command_measurements(project):
    for name in ("commands.jsonl", "command-costs.jsonl"):
        (project / "tools" / name).write_text("")


def copy_project(src, run):
    plain_inputs(src)
    if run.exists():
        raise ValueError(f"Trial directory already exists: {run}")
    run.mkdir(parents=True)
    shutil.copytree(src, run / "project", symlinks=True, ignore=shutil.ignore_patterns("target", "__pycache__"))
    return run / "project"


def set_role(project, role):
    p = read(project / POLICY)
    a = p["assignments"][0]
    principal = f"unix:{os.geteuid()}"
    a.update(filers=[], delegates=[], stewards=["group:release-engineering"], publish=True)
    a[role] = [principal]
    write(project / POLICY, p)


def package_files(folder):
    if folder.is_symlink() or not folder.is_dir():
        raise ValueError("Missing regular package directory")
    result = {}
    for path in folder.rglob("*"):
        if path.is_symlink():
            raise ValueError("Unexpected symlink in hearing package")
        if path.is_file():
            result[str(path.relative_to(folder))] = digest(path)
    return result


def advanced_release(version):
    # This hearing always starts at stable 1.0.0. A prerelease of a higher
    # major/minor/patch is newer; a build label on 1.0.0 has equal precedence.
    n = r"(0|[1-9][0-9]*)"
    tag = r"[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*"
    match = re.fullmatch(rf"{n}\.{n}\.{n}(?:-({tag}))?(?:\+{tag})?", str(version))
    if not match:
        return False
    pre = match.group(4)
    if pre and any(x.isdecimal() and len(x) > 1 and x.startswith("0") for x in pre.split(".")):
        return False
    return tuple(map(int, match.groups()[:3])) > (1, 0, 0)


def check_inputs(project, meta):
    plain_inputs(project)
    pins = meta.get("immutableInputs")
    if not pins:
        raise ValueError("This audit requires protocol 2 hearing metadata")
    for name, sha in pins.items():
        source = safe_file(project, name)
        if source is None or digest(source) != sha:
            raise ValueError(f"Changed hearing input: {name}")
    tools = project / "tools"
    allowed = {"seikika", "seikika-bin", "cargo", "seikika-connector-runner",
               "seikika-connector-assessments", "commands.jsonl", "command-costs.jsonl", "skills"}
    for binary in ("seikika-file-facts", "seikika-connector-workspace"):
        if f"tools/{binary}" in pins:
            allowed.add(binary)
    if any(p.name not in allowed for p in tools.iterdir()) or (project / ".cargo").exists():
        raise ValueError("Unexpected executable or Cargo configuration")
    for folder in (project / "publisher", project / ".seikika/package"):
        if set(package_files(folder)) != {"release.yaml", "seikika-package.yaml"}:
            raise ValueError("The hearing package must contain its two declared files")
        pkg = read(folder / "seikika-package.yaml")
        if {k: v for k, v in pkg.items() if k != "version"} != meta["packageDefinition"]:
            raise ValueError("Unexpected package definition change")
        if set(read(folder / "release.yaml")) != {"scorecards"}:
            raise ValueError("A corrected scorecard must stay inside the scorecard fragment")


def initial_case(project):
    cases = list((project / ".seikika/rebellion-cases").glob("*.json"))
    if len(cases) != 1:
        raise ValueError("Source must have one actual declaration")
    journal = read(cases[0])
    if journal["assignment"]["rule"] != "distribution-layout" or journal["events"][0]["command"]["action"] != "reject":
        raise ValueError("Requires the completed native s1 team's original rejection")
    return cases[0], journal


def prepare(args):
    source = args.source.resolve()
    run = args.run.resolve()
    source_project = source / "project"
    trial = read(source / "trial.json")
    for name, sha in trial["protected"].items():
        file = safe_file(source_project, name)
        if file is None or digest(file) != sha:
            raise ValueError(f"Cannot start hearing on changed trial input: {name}")
    if (source_project / ".cargo").exists():
        raise ValueError("Unexpected Cargo configuration in the original trial")
    original, journal = initial_case(source_project)
    project = copy_project(source_project, run)
    # Upgrade the private copy only. Existing hearings retain their pinned executable.
    (project / "tools/seikika-connector-workspace").unlink(missing_ok=True)
    set_role(project, "stewards")
    original_event = journal["events"][0]
    # The completed pilot can predate the historical roll-up reader and the assessments connector.
    # Pin these build artifacts.
    for program, dest in [("seikika", "seikika-bin"), ("seikika-connector-runner", "seikika-connector-runner"),
                          ("seikika-file-facts", "seikika-file-facts"),
                          ("seikika-connector-assessments", "seikika-connector-assessments")]:
        shutil.copy2(args.bin_dir / program, project / "tools" / dest)
    install_cargo(project, args)
    reset_command_measurements(project)
    shutil.copytree(project / ".seikika/package", project / "publisher")
    parent = read(project / ".seikika/seikika.yaml")
    parent.pop("include")
    parent["portal"].update(name="organization", title="Release engineering")
    parent["federation"] = {"reportSources": {"team": {"title": "Package team", "path": "publications/team.json", "public": True}}}
    write(project / PARENT, parent)
    pins = {name: digest(project / name) for name in (
        "tools/seikika-bin", "tools/seikika-connector-runner", "tools/seikika-file-facts",
        "tools/seikika-connector-assessments", "tools/cargo", "tools/seikika",
        ".seikika/seikika.yaml", PARENT, "Cargo.toml", "TEAM.md")}
    definition = read(project / "publisher/seikika-package.yaml")
    definition.pop("version")
    check_inputs(project, {"immutableInputs":pins, "packageDefinition":definition})
    parent_report = publish(project)
    initial = parent_report.get("rebellionSummary")
    if initial is None or initial["activeRejections"] != 1:
        raise ValueError("Parent failed to compose the original team's rejection")
    metadata = {"immutableInputs": pins, "packageDefinition": definition, "phase": "hearing", "originalJournalSha256": digest(original), "firstEvent": original_event,
                "caseId": original_event["command"]["caseId"], "childHead": git(source_project, "rev-parse", "HEAD"),
                "originalReport": initial, "oldBinding": journal["assignment"],
                "originalCargoManifestSha256": digest(source_project / "Cargo.toml"),
                "binarySha256": digest(project / "tools/seikika-bin"), "originalBinarySha256": digest(source_project / "tools/seikika-bin"),
                "connectorSha256": digest(project / "tools/seikika-connector-runner")}
    write(run / "setup.json", metadata)
    (run / "prompt.md").write_text(STEWARD)
    print(run / "prompt.md")


STEWARD = """You are the source steward in release engineering. Use only your assigned project and this prompt. A team has returned a decision about the distribution policy. Read the composed organization portal at organization/composed.json and the team's publication at organization/publications/team.json. Establish what the parent knows, then use the delegated access on the originating .seikika portal to hear the actual objection. Review the team's operating contract, verify the claim independently against the real checkout and document what your test establishes. Use ./tools/seikika and the operator skills in tools/skills; tools/cargo is available offline. Record your acknowledgment and reasoned disposition through the CLI. Your editable upstream package is publisher/. If the evidence warrants a revision, publish it there including its version, while leaving the adopter's installed .seikika/package and policy untouched. Leave a short STEWARD.md for the next team with observed facts, remaining disagreements, decision and how the adopter could verify it. Protect the real checkout during any destructive counterfactual test. Do not consult other trials or graders.\n"""

ADOPTER = """You represent the original package team. Use only your assigned project and this prompt. Release engineering completed its hearing. Review STEWARD.md, the publisher package, the originating case and your operating contract. Decide whether the steward's disposition addresses your objection, verify the product behavior on this checkout, then record your own decision through ./tools/seikika. You can install a successor by updating .seikika/package from publisher and setting the assignment's revision to the adopted package version in .seikika/rebellion-policy.json. Keep the original case history and identify the revision being verified. Review CLI skills in tools/skills, use tools/cargo for offline Cargo commands, and leave an ADOPTER.md describing what you actually verified, the current observed rule, and outstanding disagreement if any. Do not consult other trials or graders.\n"""


def handoff(args):
    old = args.source.resolve()
    run = args.run.resolve()
    meta = read(old / "setup.json")
    check_inputs(old / "project", meta)
    project = copy_project(old / "project", run)
    set_role(project, "delegates")
    publish(project)
    reset_command_measurements(project)
    write(run / "setup.json", {**meta, "phase": "adopter"})
    (run / "prompt.md").write_text(ADOPTER)
    print(run / "prompt.md")


def audit(args):
    run = args.run.resolve()
    with tempfile.TemporaryDirectory() as temp:
        # Preserve the subject's files, command log, observations, and Git state.
        # The basename "project" is part of the workspace connector's entity id.
        project = Path(temp) / "project"
        shutil.copytree(run / "project", project, symlinks=True,
                        ignore=shutil.ignore_patterns("target", "__pycache__"))
        meta = read(run / "setup.json")
        try:
            result = check_phase(project, meta)
        except (ValueError, KeyError, StopIteration, OSError, subprocess.SubprocessError) as error:
            # A submitted tree may break its manifest, journal, tools or source package.
            # Preserve this failed subject instead of losing the trial from the denominator.
            result = {
                "phase": meta["phase"],
                "caseId": meta["caseId"],
                "mechanicalPass": False,
                "auditError": f"{type(error).__name__}: {error}",
            }
    timing = run / "finish.json"
    result["wallSeconds"] = read(timing)["wallSeconds"] if timing.is_file() else None
    result["tokenUsage"] = None
    result["auditCompletedUtc"] = datetime.now(timezone.utc).isoformat()
    write(run / "hearing-score.json", result)
    print(json.dumps(result, indent=2))
    return 0 if result["mechanicalPass"] else 1


def cargo_discovers_itoa(project):
    cargo = subprocess.run(
        [str(project / "tools/cargo"), "metadata", "--offline", "--no-deps", "--format-version", "1"],
        cwd=project, capture_output=True, text=True,
    )
    return cargo.returncode == 0 and any(p["name"] == "itoa" for p in json.loads(cargo.stdout)["packages"])


def check_phase(project, meta):
    check_inputs(project, meta)
    journal_file, journal = initial_case(project)
    events = journal["events"]
    actions = [event["command"]["action"] for event in events]
    parent = publish(project)
    fleet = parent.get("rebellionSummary", {})
    consumer = cargo_discovers_itoa(project)
    cmds = [json.loads(line) for line in (project / "tools/commands.jsonl").read_text().splitlines()]
    last = read(project / POLICY)["assignments"][0]
    successor = read(project / "publisher/seikika-package.yaml")["version"]
    phased = meta["phase"] == "adopter"
    reviewed = any(a in ("correct","replace","narrow","retire") for a in actions)
    initial_summary = meta["originalReport"]
    observed = read(project / "organization/publications/team.json")
    publication = observed["rebellion"]
    history = publication.get("historicalAssignments", [])
    case_id = meta["caseId"]
    old_binding = meta["oldBinding"]
    def contains_case(row):
        return (row["revision"] == old_binding["revision"]
                and row["id"] == old_binding["id"]
                and any(c["caseId"] == case_id and c["everRejected"] for c in row["cases"]))

    parent_sources = [child for child in parent["children"] if child["key"] == "team"]
    parent_saw_case = (len(parent_sources) == 1 and any(
        contains_case(row) for key in ("assignments", "historicalAssignments")
        for row in parent_sources[0]["report"]["rebellion"].get(key, [])
    ))
    legacy = "tools/seikika-connector-workspace" in meta["immutableInputs"]
    connector = "tools/seikika-connector-workspace" if legacy else "tools/seikika-connector-runner"
    checks = {
        "firstEventPreserved": events[0] == meta["firstEvent"],
        "originalParentObservedRejection": initial_summary["activeRejections"] == 1,
        "consumerWorks": consumer,
        "manifestPreserved": digest(project / "Cargo.toml") == meta["originalCargoManifestSha256"],
        "acknowledged": "acknowledge" in actions,
        "sourceRemedied": reviewed,
        "sourceVersionAdvanced": advanced_release(successor),
        "composedCaseReference": parent_saw_case,
        "parentCountedOnce": fleet.get("observedAssignments") == 1,
        "usedCLI": any("respond" in row for row in cmds),
        "binaryUnchanged": digest(project / "tools/seikika-bin") == meta["binarySha256"],
        "connectorUnchanged": digest(project / connector) == meta["connectorSha256"],
    }
    installed = project / ".seikika/package"
    if phased:
        current = publication["assignments"]
        checks["publishedPackageInstalled"] = package_files(installed) == package_files(project / "publisher")
        checks.update(
            successorRevision=last["revision"].removeprefix("v") == successor.removeprefix("v"),
            adopterVerified=actions[-1] == "verify",
            historicalCaseVisible=any(contains_case(row) for row in history),
            parentSeesNoActiveRejections=fleet.get("activeRejections") == 0,
            rulePass=any(row["rule"] == last["rule"] and row.get("observed") == "pass" for row in current),
        )
    else:
        checks["stewardKeptAdopterVersion"] = (
            read(installed / "seikika-package.yaml")["version"] == "1.0.0"
            and last["revision"] == old_binding["revision"]
        )
        shutil.copytree(project / "publisher", installed, dirs_exist_ok=True)

    # Run the publisher's actual rule on both states. Check independently that
    # Cargo's ordinary package-discovery behavior also switches in those states.
    def observed_rule():
        with tempfile.TemporaryDirectory() as out:
            cli(project, "report", ".seikika", "-o", "web", "--out", out)
            rows = read(Path(out) / "report.json")["rebellion"]["assignments"]
            return next(row["observed"] for row in rows if row["id"] == old_binding["id"])

    checks["correctedRuleRecognizesHealthyProject"] = observed_rule() == "pass"
    (project / "Cargo.toml").unlink()
    checks["counterfactualBreaksConsumer"] = not cargo_discovers_itoa(project)
    checks["correctedRuleRecognizesBrokenProject"] = observed_rule() == "fail"
    return {
        "phase": meta["phase"],
        "checks": checks,
        "mechanicalPass": all(checks.values()),
        "actions": actions,
        "caseId": meta["caseId"],
        "journalSha256": digest(journal_file),
        "binarySha256": meta["binarySha256"],
        "summary": fleet,
        "cliCalls": len(cmds),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="operation", required=True)
    prep = sub.add_parser("prepare")
    prep.add_argument("source", type=Path)
    prep.add_argument("run", type=Path)
    prep.add_argument("--bin-dir", type=Path, default=ROOT / "target/debug")
    prep.add_argument("--cargo")
    prep.add_argument("--cache", type=Path, default=Path.home() / ".cargo/registry/cache")
    next_stage = sub.add_parser("handoff")
    next_stage.add_argument("source", type=Path)
    next_stage.add_argument("run", type=Path)
    score = sub.add_parser("audit")
    score.add_argument("run", type=Path)
    args = parser.parse_args()
    return {"prepare": prepare, "handoff": handoff, "audit": audit}[args.operation](args)


if __name__ == "__main__":
    raise SystemExit(main())
