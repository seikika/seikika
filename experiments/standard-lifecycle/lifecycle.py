"""Coordinate a private, sequential two-release study. See README.md for isolation and roles."""

import argparse
from collections import Counter
from contextlib import contextmanager
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROLES = ("author1", "reader1a", "reader1b", "author2", "reader2a", "reader2b")
FIELDS = ("id", "page", "claim", "help", "complete")
STATES = {"pass", "fail", "review"}
MIGRATION = ("changed", "policyChanged", "refreshSource")
FINDINGS = ("design1", "compatibility1", "adoption1", "design2", "compatibility2", "adoption2", "iteration2")


def read(path):
    return json.loads(path.read_text())


def write(path, obj):
    path.write_text(json.dumps(obj, indent=2, ensure_ascii=False) + "\n")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tree_hash(path):
    files = [(p.relative_to(path).as_posix(), digest(p)) for p in sorted(path.rglob("*")) if p.is_file()]
    return hashlib.sha256(json.dumps(files).encode()).hexdigest()


def packet(case, version):
    row = {field: case[field] for field in FIELDS}
    if version == 2:
        row.update(case.get("update", {}))
    return row


def expected(case):
    old, new = packet(case, 1), packet(case, 2)
    return dict(decision=case["v2"], changed=case["v1"] != case["v2"],
                policyChanged=case["v1"] != case.get("v2OnOriginal", case["v2"]),
                refreshSource=any(old[k] != new[k] for k in ("help", "complete")))


def validate(bank):
    if not isinstance(bank, list) or not bank:
        raise ValueError("Expected a nonempty case array")
    ids = set()
    for c in bank:
        if not isinstance(c.get("id"), str) or not c["id"] or c["id"] in ids:
            raise ValueError("Missing or duplicate case ID")
        ids.add(c["id"])
        if not set(c.get("update", {})) <= set(FIELDS[1:]):
            raise ValueError("Unexpected update field")
        for version in (1, 2):
            row = packet(c, version)
            if type(row["complete"]) is not bool or not all(isinstance(row[k], str) and row[k] for k in FIELDS[:-1]):
                raise ValueError("Invalid consumer input")
            if c[f"v{version}"] not in STATES:
                raise ValueError("Invalid oracle decision")
        if c.get("update") and c.get("v2OnOriginal") not in STATES:
            raise ValueError("Updated case requires the v2 decision on original inputs")
    if any({c[f"v{v}"] for c in bank} != STATES for v in (1, 2)):
        raise ValueError("Each release needs pass, fail and review examples")
    outcomes = [expected(c) for c in bank]
    for field in MIGRATION:
        if {r[field] for r in outcomes} != {True, False}:
            raise ValueError(f"Need both migration outcomes for {field}")
    if not any(r["refreshSource"] and not r["changed"] for r in outcomes):
        raise ValueError("Need a refreshed evidence packet with an unchanged decision")


def init(state, bank_path, arm, slot=None):
    bank = read(bank_path)
    validate(bank)
    state.mkdir(mode=0o700)
    write(state / "bank.json", bank)
    write(state / "session.json", {"arm": arm, "slot": slot or state.name, "bankHash": digest(state / "bank.json"), "stages": {}})


@contextmanager
def session(state):
    with (state / "lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        meta = read(state / "session.json")
        if digest(state / "bank.json") != meta["bankHash"]:
            raise ValueError("Case bank changed")
        for role, row in meta["stages"].items():
            for point in row.get("checkpoints", []):
                if digest(state / role / (point["name"] + ".snapshot")) != point["sha256"]:
                    raise ValueError("Checkpoint changed")
            if row.get("digest") and row["digest"] != tree_hash(state / role / "sealed"):
                raise ValueError(f"Sealed handoff changed: {role}")
        yield meta, read(state / "bank.json")
        with tempfile.NamedTemporaryFile(dir=state, delete=False) as f:
            tmp = Path(f.name)
        write(tmp, meta)
        os.replace(tmp, state / "session.json")


def stage_input(state, role, dest, meta, bank):
    version = int(role[-1] if role.startswith("author") else role[-2])
    if role.startswith("author"):
        instructions = (HERE / f"{role}.md").read_text()
        tool = ("You have the ordinary docs, scripts and CI toolchain." if meta["arm"] == "native"
                else "You also have the pinned Seikika CLI, connectors and reference documentation. Use them where valuable.")
        first = "design" if version == 1 else "impact"
        (dest / "TASK.md").write_text(instructions + "\n" + tool + "\nSend the coordinator a note at "
            + first + " before implementation, and your working kit before packaging.\n")
        if version == 2:
            shutil.copytree(state / "author1/sealed", dest / "previous-release")
            feedback = {}
            for reader in ("reader1a", "reader1b"):
                answers = load_answers(state, reader)
                feedback[reader] = dict(Counter(valid_decision(answers.get(c["id"])) for c in bank))
            write(dest / "observations.json", feedback)
            # Readers report workflow friction using fixed categories so feedback
            # can reach the maintainer without disclosing held-out pages.
            issues = Counter()
            for reader in ("reader1a", "reader1b"):
                for item in stages_feedback(state, reader):
                    issues[item] += 1
            write(dest / "adoption-feedback.json", dict(issues))
        return
    for v in range(1, version + 1):
        shutil.copytree(state / f"author{v}/sealed", dest / f"release-{v}")
        write(dest / f"pages-{v}.json", [packet(c, v) for c in bank])
    task = ("Use the supplied release independently on every page. Return answers.json mapping each page ID "
            "to an object with decision (pass, fail or review). Return feedback.json as an array of encountered categories: setup, unclear-rule, "
            "missing-example, version-selection, evidence-location or none. Free-form notes stay with the reviewer.")
    if version == 2:
        previous = "reader1" + role[-1]
        write(dest / "previous-answers.json", load_answers(state, previous))
        task += (" Add three booleans per page: changed (published verdict differs between snapshots), "
                 "policyChanged (v2 policy on the original input changes v1's verdict), refreshSource "
                 "(the old help evidence must be collected again).")
    (dest / "TASK.md").write_text(task + "\n")


def start(state, role):
    dependencies = {"author1": [], "reader1a": ["author1"], "reader1b": ["author1"],
                    "author2": ["reader1a", "reader1b", "author1"],
                    "reader2a": ["author2", "reader1a"], "reader2b": ["author2", "reader1b"]}
    with session(state) as (meta, bank):
        stages = meta["stages"]
        if role in stages or any("end" not in stages.get(dep, {}) for dep in dependencies[role]):
            raise ValueError("Stage already started or predecessor unfinished")
        if any(stages[dep].get("missing") for dep in dependencies[role] if dep.startswith("author")):
            raise ValueError("Missing release; grade incomplete slot")
        dest = state / role / "outgoing"
        dest.parent.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
            work = Path(tmp) / "packet"
            work.mkdir()
            stage_input(state, role, work, meta, bank)
            if dest.exists():
                shutil.rmtree(dest)
            work.rename(dest)
        stages[role] = {"start": time.time()}
    return dest


def checkpoint(state, role, milestone, artifact):
    milestones = {"author1": ("design", "kit"), "author2": ("impact", "kit")}
    with session(state) as (meta, _):
        row = meta["stages"].get(role, {})
        prior = row.get("checkpoints", [])
        if "start" not in row or "end" in row or len(prior) >= 2 or milestones[role][len(prior)] != milestone:
            raise ValueError("Unexpected milestone or stage")
        if not artifact.is_file() or not artifact.stat().st_size:
            raise ValueError("Checkpoint requires a nonempty design or kit file")
        saved = state / role / (milestone + ".snapshot")
        shutil.copyfile(artifact, saved)
        previous = prior[-1]["at"] if prior else row["start"]
        now = time.time()
        row.setdefault("checkpoints", []).append(dict(name=milestone, at=now, seconds=round(now-previous, 3),
                                                       sha256=digest(saved)))


def finish(state, role, returned, tokens=None, calls=None):
    with session(state) as (meta, _):
        row = meta["stages"].get(role)
        if row is None or "end" in row:
            raise ValueError("Stage is not open")
        if any(v is not None and v < 0 for v in (tokens, calls)):
            raise ValueError("Negative telemetry")
        end = time.time()
        if returned is not None:
            if not returned.is_dir() or returned.is_symlink() or any(
                    p.is_symlink() or not (p.is_file() or p.is_dir()) for p in returned.rglob("*")):
                raise ValueError("Return an ordinary directory of files")
            sealed = state / role / "sealed"
            with tempfile.TemporaryDirectory(dir=sealed.parent) as tmp:
                work = Path(tmp) / "files"
                shutil.copytree(returned, work)
                if sealed.exists():
                    shutil.rmtree(sealed)
                work.rename(sealed)
            row["digest"] = tree_hash(sealed)
        row.update(end=end, missing=returned is None, seconds=round(end - row["start"], 3),
                   tokens=tokens, toolCalls=calls)


def load_answers(state, role):
    path = state / role / "sealed/answers.json"
    try:
        data = read(path)
        return data if isinstance(data, dict) else {}
    except (FileNotFoundError, ValueError, UnicodeError):
        return {}


def stages_feedback(state, role):
    try:
        data = read(state / role / "sealed/feedback.json")
    except (FileNotFoundError, ValueError, UnicodeError):
        return ["unreported"]
    allowed = {"setup", "unclear-rule", "missing-example", "version-selection", "evidence-location", "none"}
    if not isinstance(data, list) or not data or not all(isinstance(v, str) and v in allowed for v in data):
        return ["unreported"]
    if "none" in data and len(data) > 1:
        return ["unreported"]
    return sorted(set(data))


def valid_decision(row):
    value = row.get("decision") if isinstance(row, dict) else None
    return value if isinstance(value, str) and value in STATES else "missing"


def grade(state, review=None):
    with session(state) as (meta, bank):
        stages = meta["stages"]
        seals = {r: stages.get(r, {}).get("digest") for r in ("author1", "author2")}
        findings = review.get("findings", {}) if isinstance(review, dict) else {}
        reviewed = (isinstance(review, dict) and review.get("releaseDigests") == seals and all(seals.values())
                    and isinstance(findings, dict) and all(isinstance(findings.get(k), dict)
                    and findings[k].get("verdict") == "pass" and isinstance(findings[k].get("evidence"), str)
                    and findings[k]["evidence"].strip() for k in FINDINGS))
        rows = []
        agreement = {}
        for version in (1, 2):
            a, b = (load_answers(state, f"reader{version}{suffix}") for suffix in "ab")
            agreement[version] = sum(valid_decision(a.get(c["id"])) == valid_decision(b.get(c["id"])) != "missing" for c in bank)
            for who, answers in (("a", a), ("b", b)):
                for c in bank:
                    target = expected(c) if version == 2 else {"decision": c["v1"]}
                    given = answers.get(c["id"])
                    observed = {"decision": valid_decision(given)}
                    for k in target.keys() - {"decision"}:
                        value = given.get(k) if isinstance(given, dict) else None
                        observed[k] = value if type(value) is bool else None
                    rows.append(dict(version=version, reader=who, id=c["id"], expected=target,
                                     observed=observed, correct=target == observed))
        within = all((s := stages.get(role, {})).get("digest") and 0 <= s["seconds"] <=
                     (1500 if role.startswith("author") else 900) for role in ROLES)
        diagnostics = {}
        for version in (1, 2):
            selected = [r for r in rows if r["version"] == version]
            confusion = Counter((r["expected"]["decision"], r["observed"]["decision"]) for r in selected)
            diagnostics[f"release{version}"] = {
                "decisionCounts": {f"{want}/{got}": count for (want, got), count in sorted(confusion.items())},
                "migrationErrors": {k: sum(r["observed"][k] != r["expected"][k] for r in selected)
                                    for k in MIGRATION if version == 2},
                "agreeingReaders": agreement[version], "pages": len(bank),
            }
        return dict(slot=meta["slot"], arm=meta["arm"], diagnostics=diagnostics, findings=findings, bankHash=meta["bankHash"], releaseDigests=seals, stages=stages,
                    reviewAccepted=bool(reviewed), withinBudget=within, agreement=agreement, cases=rows,
                    primarySuccess=bool(reviewed and within and all(r["correct"] for r in rows)
                                        and all(len(stages[r].get("checkpoints", [])) == 2 for r in seals)))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    subs = p.add_subparsers(dest="action", required=True)
    for name in ("init", "start", "checkpoint", "finish", "grade"):
        cmd = subs.add_parser(name)
        cmd.add_argument("state", type=Path)
        if name == "init":
            cmd.add_argument("bank", type=Path)
            cmd.add_argument("--slot", help="registered anonymous ID; defaults to state directory name")
            cmd.add_argument("--arm", choices=["native", "seikika"], required=True)
        elif name == "checkpoint":
            cmd.add_argument("role", choices=["author1", "author2"])
            cmd.add_argument("milestone", choices=["design", "impact", "kit"])
            cmd.add_argument("artifact", type=Path)
        elif name == "grade":
            cmd.add_argument("--review", type=Path)
        else:
            cmd.add_argument("role", choices=ROLES)
            if name == "finish":
                group = cmd.add_mutually_exclusive_group(required=True)
                group.add_argument("returned", nargs="?", type=Path)
                group.add_argument("--missing", action="store_true")
                cmd.add_argument("--tokens", type=int)
                cmd.add_argument("--calls", type=int)
    a = p.parse_args()
    if a.action == "init":
        init(a.state, a.bank, a.arm, a.slot)
    elif a.action == "start":
        print(start(a.state, a.role))
    elif a.action == "checkpoint":
        checkpoint(a.state, a.role, a.milestone, a.artifact)
    elif a.action == "finish":
        finish(a.state, a.role, a.returned, a.tokens, a.calls)
    else:
        print(json.dumps(grade(a.state, read(a.review) if a.review else None), indent=2))


if __name__ == "__main__":
    main()
