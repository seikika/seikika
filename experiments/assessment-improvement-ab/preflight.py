#!/usr/bin/env python3
"""Exercise the review transport with scripted adapters and a frozen fixture oracle."""

import argparse
from collections import Counter
import csv
from copy import deepcopy
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import time


ROOT = Path(__file__).resolve().parents[2]
REVIEWER = "fixture-reviewer"
ENTITIES = [f"assessment:quality/thing:{name}" for name in ("alpha", "beta")]
CRITERIA = ["supported", "complete"]

# Each tuple gives an independent expectation for ready, rejected, and unreturned counts.
ORACLE = {
    "clean": (2, 0, 0), "partial": (1, 0, 1), "subject": (1, 1, 0),
    "rubric": (1, 1, 0), "contributor": (1, 1, 0), "unknown": (2, 1, 0),
    "duplicate": (1, 2, 0), "malformed": (1, 1, 0), "unrelated-tree": (2, 0, 0),
    "out-of-queue": (1, 1, 0), "path": (1, 1, 0),
    "changed-original-citation": (1, 1, 0), "changed-reviewer-evidence": (1, 1, 0),
    "missing-reviewer-evidence": (1, 1, 0), "changed-destination": (1, 1, 0),
}


def git(repo, *arguments):
    return subprocess.check_output(["git", "-C", str(repo), *arguments]).decode().strip()


def fixture_repository(repo):
    repo.mkdir()
    git(repo, "init", "-q")
    git(repo, "config", "user.name", "Fixture")
    git(repo, "config", "user.email", "fixture@example.invalid")
    paths = ["notes.md"]
    for index in range(len(ENTITIES)):
        paths.extend([f"docs/source-{index}.md", f"checks/evidence-{index}.json",
                      f".seikika/assessments/originals/{index}.yaml", f".seikika/assessments/reviews/{index}.yaml"])
    for path in paths:
        destination = repo / path
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text("original fixture\n")
    git(repo, "add", ".")
    git(repo, "commit", "-qm", "initial")
    base = revision(repo)
    revisions = {}
    for name, path in (
        ("unrelated-tree", "notes.md"), ("changed-original-citation", "docs/source-0.md"),
        ("changed-reviewer-evidence", "checks/evidence-0.json"),
        ("changed-destination", ".seikika/assessments/reviews/0.yaml"),
    ):
        git(repo, "checkout", "--quiet", "--detach", base["commit"])
        (repo / path).write_text(f"{name} fixture change\n")
        git(repo, "add", "--", path)
        git(repo, "commit", "-qm", name)
        revisions[name] = revision(repo)
    revisions["missing-reviewer-evidence"] = revisions["unrelated-tree"]
    return base, revisions


def revision(repo):
    return {"commit": git(repo, "rev-parse", "HEAD"), "tree": git(repo, "rev-parse", "HEAD^{tree}"), "dirty": False}


def save(path, value):
    raw = (json.dumps(value, indent=2, sort_keys=True) + "\n").encode()
    path.write_bytes(raw)
    return hashlib.sha256(raw).hexdigest()


def inputs():
    rubric = {"name": "assessment-quality", "criteria": [{"name": key} for key in CRITERIA]}
    rows = []
    for index, entity in enumerate(ENTITIES):
        subject = f"{index + 1:012x}"
        path = f"assessments/reviews/{index}.yaml"
        rows.append({
            "action": "independent-review", "entity": entity, "assessedEntity": entity.split("/", 1)[1],
            "assessmentPath": path, "subjectPath": f".seikika/assessments/originals/{index}.yaml",
            "originalAssessor": "fixture-author", "originalContributors": ["fixture-contributor"],
            "rubric": "assessment-quality",
            "versions": {"subject": {"current": subject}, "rubric": {"current": "a" * 64}},
            "brief": {
                "entity": entity, "subjectHash": subject, "rubricHash": "a" * 64, "file": path,
                "facts": {
                    "summary": f"Review the original record for {entity}.", "cited": [f"docs/source-{index}.md"],
                },
            },
        })
    queue = {
        "scope": {"entities": ENTITIES, "action": None, "rubric": "assessment-quality", "campaign": None},
        "queue": rows,
        "rubrics": {"assessment-quality": rubric},
        "invalid": {}, "unmatchedCampaignEntities": [], "pendingByAction": {"independent-review": 2},
    }
    manifest = {
        "schemaVersion": 1, "status": "checked", "exitCode": 0,
        "repository": {"commit": "1" * 40, "tree": "2" * 40, "dirty": False},
        "mode": "fixtures", "manifestSha256": "3" * 64, "binarySha256": "4" * 64,
        "skippedConnectors": [],
        "scope": {
            "queue": True, "output": "json", "withBriefs": True, "reviewer": REVIEWER,
            "rubric": "assessment-quality", "action": None, "campaign": None,
            "entities": ENTITIES, "limit": None,
        },
    }
    ballots = [
        {"entity": entity, "evidencePaths": [f"checks/evidence-{index}.json"], "verdicts": [
            {"criterion": criterion, "verdict": "pass", "reason": "The fixture source supports this verdict."}
            for criterion in CRITERIA
        ]}
        for index, entity in enumerate(ENTITIES)
    ]
    ballots[1]["verdicts"][0].update(verdict="fail", suggestion="Correct the cited source evidence.")
    return queue, manifest, ballots


def case(name):
    queue, manifest, ballots = inputs()
    first = queue["queue"][0]
    if name == "partial":
        ballots.pop()
    elif name == "subject":
        first["versions"]["subject"]["current"] = "c" * 12
    elif name == "rubric":
        first["versions"]["rubric"]["current"] = "d" * 64
    elif name == "contributor":
        ballots[0]["contributors"] = [" FIXTURE-CONTRIBUTOR "]
    elif name == "unknown":
        ballots.append({"entity": "unassigned", "verdicts": []})
    elif name == "duplicate":
        ballots.append(deepcopy(ballots[0]))
    elif name == "malformed":
        ballots[0]["verdicts"].pop()
    elif name == "out-of-queue":
        queue["queue"].pop(0)
    elif name == "path":
        first["assessmentPath"] = "assessments/renamed/0.yaml"
    elif name == "missing-reviewer-evidence":
        ballots[0].pop("evidencePaths")
    return queue, manifest, ballots


def run(output, name, command, events):
    started = time.perf_counter_ns()
    proc = subprocess.run(command, capture_output=True, check=False)
    elapsed = time.perf_counter_ns() - started
    stdout, stderr = f"{name}.stdout", f"{name}.stderr"
    (output / stdout).write_bytes(proc.stdout)
    (output / stderr).write_bytes(proc.stderr)
    events.append({
        "event": "tool_finished", "tool": name, "elapsed_ns": elapsed, "exit_code": proc.returncode,
        "stdout_artifact": stdout, "stderr_artifact": stderr,
        "bytes": len(proc.stdout) + len(proc.stderr), "provider_usage": None,
    })
    return proc


def row_key(row):
    return (
        row["subjectPath"], row["assessmentPath"], row["versions"]["subject"]["current"],
        row["versions"]["rubric"]["current"],
        sorted([row["originalAssessor"], *row.get("originalContributors", [])]),
    )


def checklist(issued, current, ballots, modified):
    indexed = {row["entity"]: row for row in current}
    multiplicity = Counter(ballot["entity"] for ballot in ballots)
    results = []
    for ballot in ballots:
        entity = ballot["entity"]
        current_row = indexed.get(entity)
        previous = issued.get(entity)
        usable = (
            multiplicity[entity] == 1 and previous and current_row and row_key(current_row) == previous
            and current_row["action"] == "independent-review"
            and Counter(vote["criterion"] for vote in ballot["verdicts"]) == Counter(CRITERIA)
            and {value.strip().lower() for value in ballot.get("contributors", [])}.isdisjoint(previous[4])
        )
        if usable and modified:
            source_paths = set(current_row["brief"]["facts"]["cited"])
            review_paths = set(ballot.get("evidencePaths", []))
            protected = {previous[0], f".seikika/{previous[1]}"} | source_paths | review_paths
            usable = bool(source_paths and review_paths and modified.isdisjoint(protected))
        results.append({"entity": entity, "status": "ready" if usable else "rejected"})
    return results, sorted(issued.keys() - multiplicity.keys())


def baseline(output, opening, current, ballots, modified, events, composed=False):
    started = time.perf_counter_ns()
    if composed:
        handoffs = deepcopy(opening)
        handoffs["scope"]["action"] = "hand-off-review"
        handoffs["pendingByAction"] = {"hand-off-review": len(ENTITIES)}
        for row in handoffs["queue"]:
            row["action"] = "hand-off-review"
            del row["brief"]
        save(output / "handoffs.json", handoffs)
        proc = run(output, "csv-export", [
            sys.executable, str(ROOT / "scripts/assessment-handoff.py"), str(output / "handoffs.json"),
        ], events)
        require_exit(proc, (0,))
        issued = {
            row["assessment"]: (
                row["original_path"], row["review_path"], row["subject_hash"], row["rubric_hash"],
                sorted(json.loads(row["original_participants"])),
            )
            for row in csv.DictReader(io.StringIO(proc.stdout.decode()))
        }
    else:
        issued = {row["entity"]: row_key(row) for row in opening["queue"]}
    results, unreturned = checklist(issued, current["queue"], ballots, modified)
    path = output / "receipt.json"
    save(path, {"results": results, "unreturned": unreturned})
    events.append({
        "event": "adapter_finished", "elapsed_ns": time.perf_counter_ns() - started,
        "bytes": path.stat().st_size, "receipt_artifact": "receipt.json", "provider_usage": None,
    })
    return results, unreturned


def require_exit(proc, codes):
    if proc.returncode not in codes:
        raise RuntimeError(f"adapter exited {proc.returncode}: {proc.stderr.decode()}")


def candidate(output, script, repo, opening, original_run, current, current_run, ballots, events, roles=None):
    command = [sys.executable, str(script)]
    for key, body, manifest in (("open", opening, original_run), ("current", current, current_run)):
        path = output / f"{key}.json"
        manifest["outputSha256"] = save(path, body)
        save(output / f"{key}.run.json", manifest)
    issue_args = command + [
        "issue", "--queue", str(output / "open.json"), "--manifest", str(output / "open.run.json"),
        "--reviewer", REVIEWER, "--kind", "agent",
    ]
    if roles:
        path = output / "cohort.json"
        save(path, roles)
        issue_args += ["--cohort", str(path)]
    issue = run(output, "issue", issue_args, events)
    require_exit(issue, (0,))
    packet = json.loads(issue.stdout)
    ids = {item["entity"]: item["id"] for item in packet["assignments"]}
    results = [
        {key: value for key, value in ballot.items() if key != "entity"}
        | {"assignmentId": ids.get(ballot["entity"], "unknown")}
        for ballot in ballots
    ]
    save(output / "return.json", {"format": "seikika-assessment-return/v1", "reviewer": REVIEWER, "results": results})
    receipt = run(output, "receive", command + [
        "receive", "--queue", str(output / "current.json"), "--manifest", str(output / "current.run.json"),
        "--reviewer", REVIEWER, "--packet", str(output / "issue.stdout"), "--results", str(output / "return.json"),
        "--at", "2026-11-28", "--repo", str(repo),
    ], events)
    require_exit(receipt, (0, 1))
    parsed = json.loads(receipt.stdout)
    returned_ids = {assignment_id: entity for entity, assignment_id in ids.items()}
    for result in parsed["results"]:
        if result["status"] == "ready":
            document = result["assessment"]
            assert document["entity"] == returned_ids[result["assignmentId"]]
            assert document["verdicts"] == next(ballot["verdicts"] for ballot in ballots
                                                if ballot["entity"] == document["entity"])
    return parsed["results"], parsed["unreturned"]


def control_probes(output, script, repo, revision):
    for name in ("unchanged", "changed"):
        path = output / f"control-{name}"
        path.mkdir()
        opening, original_run, ballots = inputs()
        current, current_run, _ = inputs()
        original_run["repository"] = current_run["repository"] = revision
        if name == "changed":
            current["queue"][1]["versions"]["subject"]["current"] = "e" * 12
        events = []
        results, unreturned = candidate(
            path, script, repo, opening, original_run, current, current_run, ballots[:1], events,
            roles={ENTITIES[0]: "returning", ENTITIES[1]: "control"},
        )
        packet = json.loads((path / "issue.stdout").read_text())
        receipt = json.loads((path / "receive.stdout").read_text())
        assert [item["role"] for item in packet["assignments"]] == ["returning"]
        assert len(results) == 1 and results[0]["status"] == "ready" and not unreturned
        assert receipt["controls"] == [{"entity": ENTITIES[1], "status": name}]
        assert events[-1]["exit_code"] == int(name == "changed")
        (path / "events.jsonl").write_text("".join(json.dumps(event) + "\n" for event in events))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--candidate", type=Path, default=ROOT / "scripts/assessment-intake.py")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=False)
    repo = args.output / "checkout"
    base, revisions = fixture_repository(repo)
    summary = []
    for name, expected in ORACLE.items():
        for arm in ("native", "composed", "seikika"):
            output = args.output / name / arm
            output.mkdir(parents=True)
            opening, original_run, _ = inputs()
            current, current_run, ballots = case(name)
            original_run["repository"] = base
            current_run["repository"] = revisions.get(name, base)
            modified = set(git(repo, "diff", "--name-only", base["commit"],
                               current_run["repository"]["commit"]).splitlines())
            events = []
            if arm == "seikika":
                outcomes, unreturned = candidate(
                    output, args.candidate, repo, opening, original_run, current, current_run, ballots, events,
                )
            else:
                outcomes, unreturned = baseline(output, opening, current, ballots, modified, events, arm == "composed")
            actual = (sum(row["status"] == "ready" for row in outcomes),
                      sum(row["status"] == "rejected" for row in outcomes), len(unreturned))
            summary.append({"case": name, "arm": arm, "expected": expected, "actual": actual,
                            "agrees": actual == expected})
            (output / "events.jsonl").write_text("".join(json.dumps(event) + "\n" for event in events))
    save(args.output / "summary.json", summary)
    for arm in ("native", "composed", "seikika"):
        rows = [row for row in summary if row["arm"] == arm]
        print(f"{arm}: {sum(row['agrees'] for row in rows)}/{len(rows)} agree with the fixture oracle")
        for row in rows:
            if not row["agrees"]:
                print(f"  {row['case']}: expected {row['expected']}, got {row['actual']}")
    control_probes(args.output, args.candidate, repo, base)
    print("Cohort controls: unchanged and changed outcomes verified.")
    return int(not all(row["agrees"] for row in summary))


if __name__ == "__main__":
    sys.exit(main())
