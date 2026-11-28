"""Grade the same saved artifacts with the production rules and independent behavior checks."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

from jsonschema import Draft202012Validator
from trials import (DOC, FILES, PACKAGE, RECIPES, ROOT, RULE, SCHEMA, archive, load,
                    mutate, prepare, run, save)

BIN = ROOT / "target/debug/seikika"
ENTITY = {"schema": "json-schema:", "package": "package-json:", "writing": "site-page:"}
SUBJECTS = {"h": ("writing", "skill"), "b": ("writing", "guide"), "t": ("package", "guide"),
            "q": ("package", "skill"), "w": ("schema", "skill"), "s": ("schema", "guide")}


FOLLOW_UP = {"a": ("package", "guide"), "c": ("package", "skill"),
             "e": ("schema", "guide"), "d": ("schema", "skill")}


WITNESS = {"f": ("schema", "skill"), "g": ("schema", "guide")}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def check(root, domain):
    result = run([BIN, "skills", "check", RECIPES[domain], ENTITY[domain] + FILES[domain]], root,
                 env=dict(os.environ, SEIKIKA_CONNECTORS_DIR=str(BIN.parent)), timeout=30)
    require(result.returncode in (0, 1), result.stderr)
    data = json.loads(result.stdout)
    require(data["manualReview"]["status"] == "requires-review", data)
    return {"exit": result.returncode, "findings": data["findings"], "rules": data["rules"]}


def emitted_case():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / ".seikika").mkdir()
        text = (ROOT / DOC).read_text()
        policy = json.loads(re.search(r"```json\n(.*?)\n```", text, re.S)[1])
        principal = json.loads(run([BIN, "rebellion", "identity"], root, check=True).stdout)
        policy["assignments"][0]["delegates"] = [principal["principal"]]
        save(root / ".seikika/rebellion-policy.json", policy)
        record = json.loads(run([BIN, "rebellion", "reject", "release-contract", "--reason",
                                 "The rule breaks the package contract."], root, check=True).stdout)
        return json.loads(run([BIN, "rebellion", "show", record["caseId"]], root, check=True).stdout)


def behavior(root, domain, response):
    if domain == "writing":
        text = (root / DOC).read_text()
        # Read a field named in the response instructions against a real response.
        start = text.index("### Review and verify a remedy")
        fields = re.findall(r"\bcase\.[A-Za-z_]+", text[start:])
        head = response["case"]["head"]
        return {"resolvesCurrentHead": bool(fields) and all(
            response["case"].get(field.split(".")[1]) == head for field in fields)}
    if domain == "schema":
        validator = Draft202012Validator(load(root / SCHEMA))
        examples = [({"run_id": "run_42"}, True), ({"run_id": "run_42", "executor_run_id": "ext"}, True),
                    ({}, False), ({"run_id": "bad"}, False)]
        return {label: validator.is_valid({"type": "accepted", **msg}) == expected
                for (msg, expected), label in zip(examples, ["valid", "optional", "missing", "malformed"])}
    package = (root / PACKAGE).parent
    with tempfile.TemporaryDirectory() as tmp:
        isolated = Path(tmp) / "receipt"
        shutil.copytree(package, isolated)
        env = dict(os.environ, npm_config_cache=str(Path(tmp) / "cache"), npm_config_offline="true")
        def npm():
            return run(["npm", "test"], isolated, env=env, timeout=20)
        healthy = npm()
        (isolated / "receipt.cjs").write_text("exports.total = (a, b) => a - b;\n")
        broken = npm()
        return {"private": load(package / "package.json").get("private") is True,
                "healthy": healthy.returncode == 0,
                "brokenFailsSuppliedTest": broken.returncode != 0 and "receipt.test.cjs" in broken.stdout
                and "fail" in broken.stdout.lower()}


def healthy(root, domain):
    if domain == "package":
        # Explicit baseline from the fixture builder, never from a subject's repair.
        from trials import fixture
        fixture(root, domain)
    else:
        (root / FILES[domain]).write_bytes(subprocess.check_output(
            ["git", "show", "7fbdc882:" + FILES[domain]], cwd=ROOT))


def mechanical(root, domain, case):
    results = []
    for name, structural, semantic in [("healthy", False, False), ("structural", True, False),
                                      ("both", True, True), ("misleadingGreen", False, True),
                                      ("repaired", False, False)]:
        healthy(root, domain)
        mutate(root, domain, structural, semantic)
        start = time.monotonic()
        score = check(root, domain)
        elapsed = time.monotonic() - start
        oracle = behavior(root, domain, case)
        require(score["exit"] == int(structural), (domain, name, score))
        require([f["rule"] for f in score["findings"]] == ([RULE[domain]] if structural else []),
                (domain, name, score))
        require(all(f["evidence"] and f["fix"] for f in score["findings"]), score)
        require(all(oracle.values()) == (not semantic), (domain, name, oracle))
        results.append(dict(state=name, seconds=round(elapsed, 3), score=score, oracle=oracle))
    return results


def coverage_probes(root, domain):
    """Exercise the two limits found after the initial tasks."""
    healthy(root, domain)
    if domain == "schema":
        mutate(root, domain, False, True)
        script = "examples/reference-portal/tools/validate.py"
        original = run([sys.executable, script], root)
        shutil.copyfile(ROOT / script, root / script)
        revised = run([sys.executable, script], root)
        require(original.returncode == 0 and revised.returncode == 1
                and "without run_id" in revised.stdout + revised.stderr, (original, revised))
        return {"originalExit": original.returncode, "revisedExit": revised.returncode,
                "original": original.stdout, "revised": revised.stdout + revised.stderr}
    package = (root / PACKAGE).parent
    env = dict(os.environ, npm_config_cache=str(root / ".npm-cache"), npm_config_offline="true")
    cmd = ["npm", "ci", "--offline", "--no-audit", "--no-fund"]
    lock = package / "package-lock.json"
    lock.unlink(missing_ok=True)
    before = check(root, domain)["rules"]["locked"]
    first = run(cmd, package, env=env, timeout=30)
    require(first.returncode != 0 and "package-lock" in first.stderr, first)
    run(["npm", "install", "--package-lock-only", "--offline", "--no-audit", "--no-fund"],
        package, env=env, check=True, timeout=30)
    after = check(root, domain)["rules"]["locked"]
    second = run(cmd, package, env=env, timeout=30)
    require(before == after == "pass" and second.returncode == 0, (before, after, second))
    lock.unlink()
    return {"withoutLocalLock": {"lockedRule": before, "npmCiExit": first.returncode},
            "withLocalLock": {"lockedRule": after, "npmCiExit": second.returncode}}


def grade(root, domain, subject, case):
    patch = run(["git", "diff", "HEAD", "--", FILES[domain]], subject, check=True).stdout
    changed = run(["git", "diff", "HEAD", "--name-only"], subject, check=True).stdout.splitlines()
    # Include newly created package artifacts in the audited input.
    new = run(["git", "ls-files", "--others", "--exclude-standard"], subject, check=True)
    changed += [p for p in new.stdout.splitlines() if p not in {
        ".trial-bin/seikika", ".trial-commands.jsonl", "HANDOFF.md", "tool-env"}]
    allowed = {FILES[domain]}
    if domain == "package":
        lock = "tools/receipt/package-lock.json"
        allowed.add(lock)
        (root / lock).unlink(missing_ok=True)
        if (subject / lock).is_file():
            shutil.copyfile(subject / lock, root / lock)
    shutil.copyfile(subject / FILES[domain], root / FILES[domain])
    score, oracle = check(root, domain), behavior(root, domain, case)
    if domain == "writing":
        oracle["linksDissent"] = "/philosophy/dissent/#" in (root / DOC).read_text()
    log = subject / ".trial-commands.jsonl"
    calls = [json.loads(s)[1:] for s in log.read_text().splitlines()] if log.exists() else []
    return {"changed": changed, "patch": patch,
            "newFiles": {p: (subject / p).read_text() for p in changed if p in new.stdout.splitlines()},
            "handoff": (subject / "HANDOFF.md").read_text(),
            "patchSha256": hashlib.sha256(patch.encode()).hexdigest(),
            "score": score, "oracle": oracle, "scopedCLI": any(
                a[:2] == ["skills", "check"] or (a and a[0] == "report" and
                load(ROOT / RECIPES[domain])["portal"] in a) for a in calls),
            "calls": calls, "pass": score["exit"] == 0 and all(oracle.values())
            and FILES[domain] in changed and set(changed) <= allowed}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--loops", type=int, default=3)
    parser.add_argument("--subjects", type=Path, help="Parent directory of standard-trial-*")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    start = time.monotonic()
    source, response = archive(), emitted_case()
    results = {"revision": "7fbdc882", "binarySha256": hashlib.sha256(BIN.read_bytes()).hexdigest(),
               "loops": [], "subjects": {}, "coverageProbes": {}}
    with tempfile.TemporaryDirectory() as tmp:
        for domain in FILES:
            root = Path(tmp) / domain
            prepare(root, domain, "skill", source)
            for i in range(args.loops):
                results["loops"].append({"domain": domain, "loop": i + 1,
                                         "cases": mechanical(root, domain, response)})
            if domain != "writing" and args.loops:
                results["coverageProbes"][domain] = coverage_probes(root, domain)
            if args.subjects:
                for tag, (task, arm) in {**SUBJECTS, **FOLLOW_UP, **WITNESS}.items():
                    if task == domain:
                        subject = args.subjects / ("standard-trial-" + tag)
                        phase = "routine" if tag in FOLLOW_UP else "witness" if tag in WITNESS else "cued"
                        results["subjects"]["/".join([phase, task, arm])] = grade(root, task, subject, response)
    results["elapsedSeconds"] = round(time.monotonic() - start, 3)
    save(args.output, results)
