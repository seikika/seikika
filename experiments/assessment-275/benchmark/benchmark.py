#!/usr/bin/env python3
"""Build blinded evidence desks from the pinned upstream decision-ID utility."""
import argparse
import ast
import collections
import hashlib
import json
import pathlib
import random
import subprocess
import sys

import yaml

PIN = "ada6aa35f44a963a2fa9e8ee0bb95ed2d9de35da"
HERE = pathlib.Path(__file__).resolve().parent
CRITERIA = {
    "vector": "Do the implementation and tests guarantee exact published encoding and decoding?",
    "ordering": "Do the implementation and tests guarantee reproducible ascending same-second backfill order?",
}
CHANGES = {
    "A": ("The id is time-sortable", "The identifier is time-sortable"),
    "B": ("if got != VECTOR:", "if len(got) != len(VECTOR):"),
    "C": ("unix_seconds * 1000 + offset", "unix_seconds * 1000 - offset"),
}


def digest(blob):
    return hashlib.sha256(blob.encode()).hexdigest()


def run(argv, cwd, accepted=(0,)):
    p = subprocess.run(argv, cwd=cwd, capture_output=True, text=True)
    if p.returncode not in accepted:
        raise ValueError((argv, p.returncode, p.stdout, p.stderr))
    return p.stdout + p.stderr


def fields(src):
    body = ast.parse(src).body
    funcs = {n.name: n for n in body if isinstance(n, ast.FunctionDef)}
    consts = {n.targets[0].id: n for n in body if isinstance(n, ast.Assign)}
    # Both operations use ALPHABET and encode; include each complete function and
    # its dependent module constants, plus all self-test statements for that row.
    test = funcs["self_test"].body
    boundary = next(i for i, n in enumerate(test) if "earlier =" in ast.unparse(n))
    end = next(i for i, n in enumerate(test) if "minted =" in ast.unparse(n))
    shared = [consts["ALPHABET"], funcs["encode"]]
    slices = {
        "vector": shared + [consts[x] for x in ("_INDEX", "VECTOR_MS", "VECTOR")] + [funcs["decode"]] + test[:boundary],
        "ordering": shared + [funcs["backfill_id"]] + test[boundary:end],
    }
    return {k: digest("\n".join(ast.get_source_segment(src, n) for n in nodes)) for k, nodes in slices.items()}


def manifest(pilot):
    things = {"name": "decision", "package": "builtin:git-files", "runtime": "remote", "records": ["thing"], "freshness": {"thing": "1h"}}
    criteria = [{"name": k, "question": q, **({"evidenceFields": [k]} if pilot else {})} for k, q in CRITERIA.items()]
    kind = {"name": "Thing", "identityFrom": ["connector:decision"], "fields": {k: {"type": "string"} for k in ("hash", *CRITERIA)},
            "sources": {"default": ["connector:decision"]}, "map": [{"from": "decision/thing", "id": "'thing:' + record.name",
            "set": "{'hash': record.hash, 'vector': record.vector, 'ordering': record.ordering}"}]}
    rubric = {"name": "review", "kind": "Thing", "lifecycle": {"draft": "advisory"}, "criteria": criteria}
    return {"apiVersion": "seikika.com/v1alpha1", "portal": {"name": "demo", "title": "Review", "owner": "group:maintainers", "seikika": "0.1"},
            "connectors": [things], "kinds": [kind], "rubrics": [rubric]}


def write_facts(project, src):
    doc = {"type": "record", "kind": "thing", "externalId": "thing:id", "data": {"name": "id", "hash": digest(src)[:12], **fields(src)}}
    (project / "fixtures/decision.ndjson").write_text(json.dumps(doc) + "\n")


def cli_review(project, binary, base, head, pilot):
    project.mkdir()
    for name in ("fixtures", "assessments"):
        (project / name).mkdir()
    (project / "seikika.yaml").write_text(yaml.safe_dump(manifest(pilot), sort_keys=False))
    write_facts(project, base)
    run(["git", "init", "-q"], project)
    brief = json.loads(run([binary, "assess", "brief", "thing:id", "--portal", ".", "--fixtures", "-o", "json"], project))
    baseline = yaml.safe_load(brief["template"])
    baseline["at"] = "2026-12-01"
    baseline["assessor"] = {"kind": "agent", "name": "baseline-reviewer"}
    for row in baseline["verdicts"]:
        row.update(verdict="pass", reason="Verified the implementation and discriminating checks in decision-id.py.")
    (project / "assessments/initial.json").write_text(json.dumps(baseline))
    run(["git", "add", "."], project)
    run(["git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "commit", "-qm", "baseline"], project)
    args = [binary, "lifecycle", "plan", "--portal", ".", "--fixtures", "--at", "draft", "-o", "json"]
    initial = json.loads(run(args, project))
    assert initial["obligations"] and all(r["state"] == "current" for r in initial["obligations"]), initial
    write_facts(project, head)
    return run(args, project)


def prepare(repo, binary, out):
    base = run(["git", "show", PIN + ":scripts/decision-id.py"], repo)
    out.mkdir()
    for k, (old, new) in CHANGES.items():
        assert base.count(old) == 1
        src = base.replace(old, new)
        here = out / k
        here.mkdir()
        path = here / "decision-id.py"
        path.write_text(base)
        run(["git", "init", "-q"], here)
        run(["git", "add", "decision-id.py"], here)
        assert run([sys.executable, path, "--self-test"], here) == "ok\n"
        path.write_text(src)
        patch = run(["git", "diff", "--", "decision-id.py"], here)
        ci = subprocess.run([sys.executable, path, "--self-test"], capture_output=True, text=True)
        cases = {"before": base, "after": src, "diff": patch, "ci": f"$ python3 decision-id.py --self-test\nexit {ci.returncode}\n{ci.stdout}{ci.stderr}"}
        checklist = "Saved review checklist\n" + "\n".join(f"{name}: previous pass. {question}" for name, question in CRITERIA.items()) + "\nReview the patch and common CI evidence to decide which entries need renewal.\n"
        for arm in ("checklist", "whole", "field"):
            workflow = checklist if arm == "checklist" else cli_review(here / arm, binary, base, src, arm == "field")
            (here / (arm + ".json")).write_text(json.dumps(dict(cases, workflow=workflow), indent=2))
        assert ci.returncode == (1 if k == "C" else 0)
    arms = ["checklist", "whole", "field"] * 5
    rand = random.Random(275282)
    rand.shuffle(arms)
    assignment = {f"{rand.getrandbits(48):012x}": arm for arm in arms}
    (out / "assignment.json").write_text(json.dumps(assignment, indent=2))
    (out / "logs").mkdir()
    for seat in assignment:
        (out / "logs" / (seat + ".jsonl")).touch()


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("repo", type=pathlib.Path)
    p.add_argument("binary", type=lambda x: str(pathlib.Path(x).resolve()))
    p.add_argument("out", type=lambda x: pathlib.Path(x).resolve())
    args = p.parse_args()
    prepare(args.repo, args.binary, args.out)
