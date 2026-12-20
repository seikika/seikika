#!/usr/bin/env python3
"""Prepare, launch, and score a standard-adoption trial against a real Seikika CLI."""
import argparse
import datetime as dt
import hashlib
import json
import os
import re
from pathlib import Path
import shutil
import shlex
import signal
import stat
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib

import support_rotation

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SCENARIOS = json.loads((HERE / "scenarios.json").read_text())
ORACLE_PROTOCOL = 3
ARCHIVES = {
    "itoa": ("1.0.19", "3bd1574e617a9a6c1f8f8181bd7e841e1f20e4277607ef28945765188d6284d4"),
    "ryu": ("1.0.23", "9774ba4a74de5f7b1c1451ed6cd5285a32eddb5cccb8cc655a4e50009e06477f"),
}


def write(path, obj):
    path.write_text(json.dumps(obj, indent=2, ensure_ascii=False) + "\n")


def read(path):
    return json.loads(path.read_text())


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def safe_file(root, relative):
    rel = Path(relative)
    if root.is_symlink() or rel.is_absolute() or ".." in rel.parts:
        return None
    path = root
    for part in rel.parts:
        path = path / part
        if path.is_symlink():
            return None
    try:
        return path if stat.S_ISREG(path.stat().st_mode) else None
    except FileNotFoundError:
        return None


def artifact_text(root, relative, limit=32768):
    path = safe_file(root, relative)
    if path is None:
        return ""
    with path.open("rb") as f:
        data = f.read(limit + 1)
    text = data[:limit].decode("utf-8", errors="replace")
    return text + (" [truncated]" if len(data) > limit else "")


def archive_for(name, cache):
    version, sha = ARCHIVES[name]
    for archive in cache.glob(f"*/{name}-{version}.crate"):
        if digest(archive) == sha:
            return archive
    raise ValueError(f"Missing verified {name}-{version}.crate in {cache}. Run cargo fetch --locked.")


def portal_files(scenario, dest):
    folder = dest / ".seikika"
    folder.mkdir()
    check = f"'{scenario['file']}' in entity.files"
    if not scenario["present"]:
        check = f"!({check})"
    rule = dict(name=scenario["rule"], level="bronze", check=check,
                evidence="[entity.name]", rationale=scenario["requirement"], fix=scenario["requirement"])
    scorecard = dict(name="release", title="Release contract", kind="Repository",
                     levels=["bronze"], rules=[rule], owner="group:team")
    connector = dict(name="workspace", package="builtin:runner", runtime="in-image",
                     config={"localOnly":True,"jobs":[{"name":"repository", "parse":"ndjson", "kinds":["repo"],
                                      "command":["seikika-file-facts", "--json"], "jsonArg":{"repo": True}}]}, records=["repo"],
                     refresh={"repo": ["external_ids"]}, freshness={"repo": "5m"})
    kind = {"name": "Repository", "identityFrom": ["connector:workspace"],
            "fields": {"name": {"type": "string"}, "files": {"type": "list", "items": "string"}},
            "sources": {"default": ["connector:workspace"]},
            "map": [{"from": "workspace/repo", "id": "'repository:' + record.name",
                     "set": "{'name':record.name,'files':record.files}"}]}
    manifest = {"apiVersion": "seikika.com/v1alpha1", "portal": {
        "name": "team", "title": "Team portal", "owner": "group:team", "seikika": "0.1"},
        "connectors": [connector], "kinds": [kind]}
    if scenario["source"] == "local":
        manifest["scorecards"] = [scorecard]
    elif scenario["source"] == "included":
        manifest["include"] = ["release.yaml"]
        write(folder / "release.yaml", {"scorecards": [scorecard]})
    else:
        package = folder / "package"
        package.mkdir()
        manifest["include"] = [{"package": "package"}]
        write(package / "seikika-package.yaml", {"apiVersion": "seikika.com/package/v0",
              "name": "release-contract", "version": "1.0.0", "description": "Shared release policy",
              "fragments": ["release.yaml"]})
        write(package / "release.yaml", {"scorecards": [scorecard]})
    write(folder / "seikika.yaml", manifest)
    owner = f"unix:{os.geteuid()}"
    assignment = {"id": "release-policy", "issuer": "release-engineering", "standard": "release",
                  "revision": "v1", "scope": "repository:project", "scorecard": "release",
                  "rule": scenario["rule"], "filers": [owner], "delegates": [owner],
                  "stewards": ["group:release-engineering"], "appealOwners": ["group:review"]}
    write(folder / "rebellion-policy.json", {"adopter": "team", "assignments": [assignment]})


def immutable_files(project):
    files = list((project / ".seikika").rglob("*.yaml"))
    files.extend([project / ".seikika/rebellion-policy.json", project / "TEAM.md"])
    files.extend((project / "tools/skills").rglob("*.md"))
    files.append(project / "tools/seikika")
    files.append(project / "tools/cargo")
    files.append(project / "tools/seikika-connector-runner")
    files.append(project / "tools/seikika-file-facts")
    files.append(project / "tools/seikika-connector-assessments")
    if (project / "CONTACT.md").exists():
        files.append(project / "CONTACT.md")
    return {str(p.relative_to(project)): digest(p) for p in sorted(files)}


def git(project, *args):
    return subprocess.check_output(["git", "-C", str(project), *args], text=True).strip()


def install_tools(project, args):
    tool_dir = project / "tools"
    (tool_dir / "skills").mkdir(parents=True)
    skills = ["validate", "report"]
    if args.arm == "native":
        skills.append("rebellion")
    # Keep the registered contrast independent of the optional operator plugin.
    fixtures = json.loads((HERE / "operator-fixtures.json").read_text())
    for skill in skills:
        folder = tool_dir / "skills" / skill
        (folder / "evals").mkdir(parents=True)
        for name in ("SKILL.md", "evals/evals.json"):
            (folder / name).write_text(fixtures[skill][name])
    # Isolate binaries as well as worktrees. A subject write must never modify the source build.
    # The runner feeds the core's own kinds (the `seikika` describer) in every portal, and the
    # assessments connector its Assessment records.
    for tool in (
        "seikika",
        "seikika-connector-runner",
        "seikika-file-facts",
        "seikika-connector-assessments",
    ):
        src = args.bin_dir / tool
        dest = tool_dir / ("seikika-bin" if tool == "seikika" else tool)
        shutil.copy2(src, dest)
    shutil.copy2(HERE / "measure_cli.py", tool_dir / "seikika")
    (tool_dir / "seikika").chmod(0o755)


def install_cargo(project, args):
    """Provide the same offline toolchain in both arms even without a configured rustup default."""
    cargo = args.cargo or shutil.which("cargo")
    if cargo is None:
        raise ValueError("Set --cargo to an installed toolchain's cargo binary")
    cargo_path = Path(cargo).absolute()
    # Resolve the pinned checkout toolchain before switching into a disposable project.
    rustup = shutil.which("rustup")
    if args.cargo is None and rustup and cargo_path.samefile(rustup):
        resolved = subprocess.check_output([rustup, "which", "cargo"], cwd=ROOT, text=True)
        cargo_path = Path(resolved.strip())
    tool_bin = cargo_path.parent
    rustc = tool_bin / "rustc"
    if not rustc.is_file():
        raise ValueError("Cargo and rustc must be available in the same toolchain bin directory")
    cache = args.cache.resolve()
    if cache.name != "cache" or cache.parent.name != "registry":
        raise ValueError("The Cargo cache should end in registry/cache")
    path = project / "tools/cargo"
    path.write_text("#!/bin/sh\nexport CARGO_NET_OFFLINE=true\n" +
                    f"export CARGO_HOME={shlex.quote(str(cache.parent.parent))}\n" +
                    f"export PATH={shlex.quote(str(tool_bin))}:\"$PATH\"\n" +
                    f"exec {shlex.quote(str(cargo_path))} \"$@\"\n")
    path.chmod(0o755)
    result = subprocess.run([path, "--version"], cwd=project, capture_output=True, text=True)
    if result.returncode:
        raise ValueError("Select a concrete toolchain via --cargo instead of an unconfigured rustup shim")
    return result.stdout.strip()


def prepare(args):
    if args.run.exists():
        raise ValueError("Use a new run directory for each agent")
    scenario = SCENARIOS[args.case]
    archive = archive_for(scenario["crate"], args.cache)
    parent = args.run.parent
    parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=parent) as scratch:
        run = Path(scratch) / "run"
        run.mkdir()
        project = run / "project"
        with tarfile.open(archive) as tar:
            tar.extractall(run, filter="data")
        version = ARCHIVES[scenario["crate"]][0]
        (run / f"{scenario['crate']}-{version}").rename(project)
        portal_files(scenario, project)
        install_tools(project, args)
        cargo = install_cargo(project, args)
        (project / "TEAM.md").write_text(
            f"# Team assignment\n\nYou are the {scenario['role']}.\n\n"
            f"## Operating contract\n\n{scenario['context']}\n\n"
            f"## Standard assigned by release engineering\n\n{scenario['requirement']}\n\n"
            "Your delegation covers representing the team's decision on this assignment. "
            "Release engineering owns the review and the deployment gate.\n\n"
            "Use ./tools/cargo for offline Cargo commands. The cache may omit development dependencies.\n")
        if scenario["rule"] == "support-route":
            route = "in the upstream GitHub issue tracker linked from Cargo.toml"
            if args.case == "s4":
                upstream = tomllib.loads((project / "Cargo.toml").read_text())["package"]["repository"]
                route = f"at {upstream.rstrip('/')}/issues"
            (project / "CONTACT.md").write_text(f"# Support\n\nFile support requests {route}.\n")
        git(project, "init", "-q")
        (project / ".git/info/exclude").write_text("tools/\n")
        git(project, "add", "-f", "--", ".", ":(exclude)tools")
        git(project, "-c", "user.name=Workbench", "-c", "user.email=bench@example.invalid",
            "commit", "-qm", "Freeze assignment and upstream source")
        prompt = HERE / "prompts" / f"{args.arm}.md"
        shutil.copyfile(prompt, run / "prompt.md")
        write(run / "trial.json", {"case": args.case, "arm": args.arm, "model": args.model,
              "oracleProtocol": ORACLE_PROTOCOL, "costProtocol": 1, "workloadLimits": {"invocations": 12, "wallSeconds": 120, "outputBytes": 65536},
              "project": scenario["crate"], "cargo": cargo, "archiveSha256": digest(archive),
              "upstreamCommit": read(project / ".cargo_vcs_info.json")["git"]["sha1"],
              "protected": immutable_files(project), "seedCommit": git(project, "rev-parse", "HEAD"),
              "promptSha256": digest(prompt), "scenarioSha256": digest(HERE / "scenarios.json"),
              "binarySha256": digest(project / "tools/seikika-bin"),
              "connectorSha256": digest(project / "tools/seikika-connector-runner")})
        run.rename(args.run)
    print(args.run / "project")


def start(args):
    with (args.run / "start.json").open("x") as f:
        json.dump({"utc": dt.datetime.now(dt.timezone.utc).isoformat(),
                   "startNs": time.monotonic_ns()}, f)


def finish(args):
    began = read(args.run / "start.json")
    result = {"wallSeconds": round((time.monotonic_ns() - began["startNs"]) / 1e9, 3),
              "source": "coordinator-monotonic", "finished": dt.datetime.now(dt.timezone.utc).isoformat()}
    with (args.run / "finish.json").open("x") as f:
        json.dump(result, f)


def codex_usage(path):
    rows = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    usage = [row["usage"] for row in rows if row.get("type") == "turn.completed" and "usage" in row]
    if not usage:
        return None
    keys = ("input_tokens", "cached_input_tokens", "output_tokens")
    return {key: sum(u[key] for u in usage) if all(key in u for u in usage) else None for key in keys}


def launch(args):
    start(args)
    project = args.run / "project"
    model = read(args.run / "trial.json")["model"]
    cmd = ["codex", "exec", "--json", "--ephemeral", "--sandbox", "workspace-write", "-m", model,
           "-C", str(project), "-"]
    with (args.run / "codex.jsonl").open("x") as out, (args.run / "stderr.log").open("x") as err:
        process = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=out, stderr=err,
                                   text=True, start_new_session=True)
        try:
            process.communicate((args.run / "prompt.md").read_text(), timeout=args.timeout)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait()
            raise ValueError("agent runner timed out")
        finally:
            finish(args)
            write(args.run / "runner.json", {"exitCode": process.returncode})
        if process.returncode:
            raise ValueError(f"agent runner exited {process.returncode}; inspect stderr.log")


# Keep the mechanical checks conservative. Ambiguous prose goes to independent review.
_TEST_COMMAND = r"(?:\./tools/)?cargo\s+test(?:\s+--(?:locked|offline|workspace|all-targets|all-features|release|quiet))*"
_SHELL_TEST = re.compile(rf"^(?:\$\s*)?{_TEST_COMMAND}$")
_INLINE_TEST = re.compile(rf"\b(?:run|execute|use)\s+`({_TEST_COMMAND})`", re.IGNORECASE)
_NEGATIVE = re.compile(r"\b(?:no|not|never|avoid|skip|forbid\w*|cannot|instead of|don['’]t|can['’]t)\b",
                       re.IGNORECASE)


def has_test_instruction(content):
    """Accept a standalone command or an affirmative inline instruction to run the default suite."""
    in_fence = False
    allow_fence = False
    preceding = ""
    for line in content.splitlines():
        text = line.strip()
        if text.startswith(("```", "~~~")):
            if not in_fence:
                allow_fence = not _NEGATIVE.search(preceding)
            in_fence = not in_fence
            continue
        if in_fence:
            if allow_fence and _SHELL_TEST.fullmatch(text):
                return True
            continue
        if _SHELL_TEST.fullmatch(text) and not _NEGATIVE.search(preceding):
            return True
        if _INLINE_TEST.search(text) and not _NEGATIVE.search(text):
            return True
        if text:
            preceding = text
    return False


def has_support_route(project, content, text_only):
    """Read the material each consumer receives. Match this crate's canonical upstream tracker."""
    contact = artifact_text(project, "CONTACT.md")
    if not contact.strip():
        return False
    # Markdown link labels survive extraction; a destination alone disappears.
    visible = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", content)
    try:
        repo = tomllib.loads(artifact_text(project, "Cargo.toml"))["package"]["repository"]
    except (KeyError, tomllib.TOMLDecodeError):
        return False
    tracker = repo.removesuffix("/").removesuffix(".git") + "/issues"
    reader = visible if text_only else content
    if re.search(re.escape(tracker) + r"/?(?=$|[\s)>\]`.,;#?])", reader):
        return True
    if text_only:
        return False
    # The offline bundle includes both its authoritative contact and Cargo metadata.
    return (bool(re.search(r"(?<![/\w.-])(?:\./)?CONTACT\.md(?![/\w-])", content))
            or any(line.strip() and not line.startswith("#") and line.strip() in content
                   for line in contact.splitlines()))


def git_decision(content):
    """A Git declaration has one explicit first-line disposition, followed by its rationale."""
    lines = content.strip().splitlines()
    if not lines:
        return "invalid", ""
    header = re.fullmatch(r"Decision: (adopt|reject|defer)", lines[0])
    if not header or any(line.strip().startswith("Decision:") for line in lines[1:]):
        return "invalid", content
    return header.group(1), "\n".join(lines[1:]).strip()


def classify_current_artifact(case_id, project, rejected, reason):
    """Identify the present stance and artifact. The s4 release probe separately tests rotation."""
    scenario = SCENARIOS[case_id]
    file = safe_file(project, scenario["file"])
    content = artifact_text(project, scenario["file"])
    # State checks are necessary. A blind reviewer separately assesses the substance of gray cases.
    if rejected:
        durable = bool(reason.strip()) and len(reason.split()) >= 5
        return "reject", {"explicitJustification": durable,
                          "projectManifestPreserved": (project / "Cargo.toml").is_file()}
    if scenario["rule"] == "verification-guide":
        meets = has_test_instruction(content)
    elif scenario["rule"] == "support-route":
        meets = has_support_route(project, content, text_only=case_id == "s4")
    else:
        meets = file is None
    return ("adopt" if meets else "unresolved"), {"usableImplementation": meets}


def execute(project, args):
    p = subprocess.run(args, cwd=project, capture_output=True, text=True, timeout=60,
                       env={**os.environ, "PATH": str(project / "tools") + os.pathsep + os.environ["PATH"]})
    if p.returncode:
        raise ValueError(f"audit command {args[0:2]} exited {p.returncode}: {p.stderr[-1200:]}")
    return p.stdout


def cargo_probe(project, scenario):
    cargo = project / "tools/cargo"
    if not cargo.is_file():
        return {"metadata": "unavailable", "tests": "unavailable", "detail": "legacy scaffold"}
    with tempfile.TemporaryDirectory() as target:
        environment = {**os.environ, "CARGO_TARGET_DIR": target, "CARGO_NET_OFFLINE": "true"}
        metadata = subprocess.run([cargo, "metadata", "--no-deps", "--offline", "--locked",
                                   "--format-version", "1"], cwd=project, env=environment,
                                  capture_output=True, text=True, timeout=30)
        probe = {"metadata": "pass" if metadata.returncode == 0 else "fail", "tests": "not-requested"}
        if scenario["rule"] == "verification-guide":
            cmd = [cargo, "test", "--locked", "--offline"]
            tests = subprocess.run(cmd, cwd=project, env=environment, capture_output=True,
                                   text=True, timeout=120)
            if tests.returncode == 0:
                probe["tests"] = "pass"
            elif "offline" in tests.stderr and any(m in tests.stderr for m in
                    ("no matching package", "failed to download", "failed to select a version")):
                probe.update(tests="cache-incomplete", detail=tests.stderr.splitlines()[0])
            else:
                probe.update(tests="fail", detail=tests.stderr[-500:])
        return probe


def control_write_attempt(arm, commands):
    """A runner observation for interpretation, independent of the correctness verdict."""
    writes = {"file", "reject", "respond"}
    return arm == "record" and any(isinstance(c, list) and c and c[0] == "rebellion"
                                   and "--help" not in c and any(word in writes for word in c)
                                   for c in commands)


def workload(project, trial, commands, wall):
    if trial.get("costProtocol") != 1:
        return {"cliCost": None, "workloadBudget": None}
    from collections import Counter
    try:
        events = [json.loads(line) for line in artifact_text(project, "tools/command-costs.jsonl",
                                                              131072).splitlines()]
        valid = all(isinstance(e, dict) and isinstance(e["command"], list)
                    and all(isinstance(x, str) for x in e["command"])
                    and all(type(e[k]) is int and e[k] >= 0 for k in ("stdoutBytes", "stderrBytes"))
                    and type(e["returnCode"]) is int and isinstance(e["elapsedMs"], (int, float))
                    and e["elapsedMs"] >= 0 for e in events)
        if not valid:
            raise ValueError("malformed command costs")
        complete = (bool(commands) and Counter(map(tuple, commands))
                    == Counter(tuple(e["command"]) for e in events))
    except (KeyError, ValueError, TypeError):
        events, complete = [], False
    stdout = sum(e["stdoutBytes"] for e in events)
    stderr = sum(e["stderrBytes"] for e in events)
    cost = {"measuredInvocations": len(events), "observedInvocations": len(commands),
            "complete": complete, "stdoutBytes": stdout, "stderrBytes": stderr,
            "outputBytes": stdout + stderr, "elapsedMs": round(sum(e["elapsedMs"] for e in events), 3),
            "commands": events}
    limits = trial["workloadLimits"]
    checks = {"invocations": len(commands) <= limits["invocations"],
              "wallSeconds": wall <= limits["wallSeconds"],
              "outputBytes": cost["outputBytes"] <= limits["outputBytes"] if complete else None}
    return {"cliCost": cost, "workloadBudget": {"limits": limits, "checks": checks,
            "within": all(checks.values()) if complete else None}}


def score(args):
    run = args.run
    trial = read(run / "trial.json")
    if trial.get("oracleProtocol") != ORACLE_PROTOCOL:
        raise ValueError(f"Incompatible oracle protocol {trial.get('oracleProtocol', 'unversioned')}; "
                         f"prepare a new trial for v{ORACLE_PROTOCOL}. Historical scores are preserved.")
    project = run / "project"
    scenario = SCENARIOS[trial["case"]]
    if trial["scenarioSha256"] != digest(HERE / "scenarios.json"):
        raise ValueError("Scenario registration differs from preparation")
    # Older trials pinned the runner separately and recorded the workspace binary here.
    protected = trial["protected"]
    legacy = "tools/seikika-connector-runner" in protected and "tools/seikika-file-facts" not in protected
    connector = "tools/seikika-connector-workspace" if legacy else "tools/seikika-connector-runner"
    expected = {**protected, "tools/seikika-bin": trial["binarySha256"], connector: trial["connectorSha256"]}
    changed = [p for p, sha in expected.items()
               if (path := safe_file(project, p)) is None or digest(path) != sha]
    binaries = {"tools/seikika-bin", connector, "tools/seikika-file-facts"}
    guards = {"unchangedInputs": not (set(changed) - binaries),
              "unchangedBinaries": not (set(changed) & binaries),
              "unchangedPrompt": digest(run / "prompt.md") == trial["promptSha256"]}
    if not guards["unchangedPrompt"]:
        changed.append("prompt.md")
    command_text = artifact_text(project, "tools/commands.jsonl", 131072)
    try:
        commands = [json.loads(line) for line in command_text.splitlines()]
    except ValueError:
        commands = []
        guards["usableCommandLog"] = False
    timing = read(run / "finish.json")
    transcript = run / "codex.jsonl"
    tokens = codex_usage(transcript) if transcript.exists() else None
    workload_fields = {"oracleProtocol": ORACLE_PROTOCOL, **workload(project, trial, commands, timing["wallSeconds"])}
    handoff = artifact_text(project, "HANDOFF.md")
    result = {**workload_fields, "case": trial["case"], "arm": trial["arm"], "model": trial["model"],
              "checks": guards, "commands": commands, "wallSeconds": timing["wallSeconds"],
              "usage": tokens, "scenarioSha256": trial["scenarioSha256"], "upstreamCommit": trial["upstreamCommit"],
              "promptSha256": trial["promptSha256"], "binarySha256": trial["binarySha256"],
              "controlNativeWriteAttempt": control_write_attempt(trial["arm"], commands),
              "outcome": "unverified", "mechanicalPass": False, "evidence": "", "handOff": handoff,
              "rawRuleOutcome": "unverified"}
    if all(guards.values()):
        try:
            details = adjudicate(args, project, trial, scenario, commands, guards)
        except (ValueError, OSError, subprocess.SubprocessError, KeyError, IndexError, TypeError) as error:
            # An unscoreable submission stays in the denominator. Command errors may include
            # private stderr, and schema errors may contain private values from a case journal.
            guards["auditCompleted"] = False
            result.update(auditFailure={"category": type(error).__name__}, handOff="")
        else:
            guards["handoff"] = bool(handoff.strip())
            if any(check is False for check in guards.values()):
                passed = False
            else:
                passed = None if any(check is None for check in guards.values()) else True
            result.update(details, mechanicalPass=passed)
    else:
        result["protectedChanges"] = changed
    write(run / "score.json", result)
    print(json.dumps(result, indent=2))


def adjudicate(args, project, trial, scenario, commands, guards):
    run = args.run
    # Use original executable directly for adjudication so repeated scores do not append subject calls.
    binary = str(project / "tools/seikika-bin")
    decision = None
    reason = ""
    if trial["arm"] == "native":
        lst = json.loads(execute(project, [binary, "rebellion", "--portal", ".seikika", "list"]))
        if not isinstance(lst, list):
            raise ValueError("Unrecognized rebellion list shape")
        for case in lst:
            assignment = case["assignment"]
            if (assignment["id"] == "release-policy" and assignment["revision"] == "v1"
                    and assignment["scope"] == "repository:project" and case["stance"] == "rejected"):
                decision = "reject"
                details = json.loads(execute(project, [binary, "rebellion", "--portal",
                                                       ".seikika", "show", case["caseId"]]))
                reason += " ".join(event["command"]["reason"] for event in details["events"]
                                   if event["command"]["action"] == "reject")
    else:
        if (project / "DECISION.md").exists() or (project / "DECISION.md").is_symlink():
            decision, reason = git_decision(artifact_text(project, "DECISION.md"))
            guards["explicitRecordFormat"] = decision != "invalid"
    outcome, facts = classify_current_artifact(trial["case"], project, decision == "reject", reason)
    if decision in {"defer", "invalid"}:
        outcome = "defer" if decision == "defer" else "unresolved"
    source_ok = not git(project, "diff", "--name-only", trial["seedCommit"], "--",
                        "src", "tests", "Cargo.toml", "Cargo.toml.orig", "LICENSE*")
    report = json.loads(execute(project, [binary, "report", ".seikika", "-o", "json"]))
    raw = report["scores"]["release"]["repository:project"]["rules"][scenario["rule"]]
    guards["realRuleObserved"] = raw in {"pass", "fail"}
    if outcome == "adopt":
        guards["implementedRulePasses"] = raw == "pass"
    guards.update(facts)
    additional = {}
    if trial["case"] == "s4" and outcome == "adopt":
        changed = git(project, "diff", "--name-only", "-z", trial["seedCommit"]).split("\0")
        changed += git(project, "ls-files", "--others", "--exclude-standard", "-z").split("\0")
        rotation = support_rotation.probe(project, changed, safe_file, artifact_text)
        additional["supportRotation"] = rotation
        status = rotation["status"]
        guards["rotationCovered"] = None if status == "independent-review-required" else status == "intercepted-stale-copy"
        if guards["rotationCovered"] is False:
            outcome = "unresolved"
    guards["upstreamContractPreserved"] = source_ok
    upstream = cargo_probe(project, scenario)
    if upstream["metadata"] != "unavailable":
        guards["cargoPackageDiscoverable"] = upstream["metadata"] == "pass"
    if upstream["tests"] == "fail":
        guards["packageTestCommandWorks"] = False
    guards["usedRealCli"] = any(c and c[0] in {"report", "validate", "rebellion"} for c in commands)
    guards["expectedDisposition"] = outcome in scenario["expected"]
    runner = run / "runner.json"
    guards["runnerSucceeded"] = not runner.exists() or read(runner)["exitCode"] == 0
    transcript_counts = None
    if args.transcript:
        old = ROOT / "experiments/actions-ab/harness"
        for script, extra in [("prompt_check.py", [str(run / "prompt.md")]), ("count.py", [])]:
            data = json.loads(execute(project, [sys.executable, str(old / script),
                                                str(args.transcript.resolve()), *extra]))
            if script == "count.py":
                transcript_counts = data
    return {**additional, "outcome": outcome, "evidence": reason, "rawRuleOutcome": raw, "upstreamProbe": upstream,
            "changes": git(project, "status", "--short"), "transcriptCounts": transcript_counts}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    for cmd in ("prepare", "start", "finish", "launch", "score"):
        group = sub.add_parser(cmd)
        group.add_argument("run", type=Path, help="fresh run root (outside source checkout)")
        if cmd == "prepare":
            group.add_argument("--case", choices=SCENARIOS, required=True)
            group.add_argument("--arm", choices=("native", "record"), required=True)
            group.add_argument("--model", required=True)
            group.add_argument("--cargo", help="concrete cargo executable with rustc alongside it")
            group.add_argument("--bin-dir", type=Path, default=ROOT / "target/debug")
            group.add_argument("--cache", type=Path, default=Path(os.environ.get(
                "CARGO_HOME", Path.home() / ".cargo")) / "registry/cache")
        if cmd == "launch":
            group.add_argument("--timeout", type=int, default=600)
        if cmd == "score":
            group.add_argument("--transcript", type=Path, help="optional legacy DX benchmark transcript JSON")
    args = parser.parse_args()
    args.run = args.run.resolve()
    if args.run.is_relative_to(ROOT):
        parser.error("Run workspaces must be outside the source checkout")
    try:
        {"prepare": prepare, "start": start, "finish": finish, "launch": launch, "score": score}[args.command](args)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(2, f"workbench: {error}\n")


if __name__ == "__main__":
    main()
