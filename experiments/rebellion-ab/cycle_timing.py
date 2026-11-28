#!/usr/bin/env python3
"""Measure a declaration, source hearing, and adopter verification using coordinator records."""
import argparse
from datetime import datetime, timezone
import json
from pathlib import Path

from workbench import read, safe_file


def utc(value):
    if value is None:
        return None
    stamp = datetime.fromisoformat(value)
    if stamp.tzinfo is None:
        raise ValueError("Cycle timestamps require a timezone")
    return stamp.astimezone(timezone.utc)


def seconds(start, end):
    if start is None or end is None:
        return None
    if end < start:
        raise ValueError("Cycle timestamps out of order")
    return round((end - start).total_seconds(), 3)


def load_record(run, filename):
    file = safe_file(run, filename)
    return read(file) if file else {}


def phase(run, name, score_file):
    started = load_record(run, "start.json")
    finished = load_record(run, "finish.json")
    score = load_record(run, score_file)
    receipt = score.get("mechanicalPass")
    # A scored failure remains visible even if its timer was never stopped.
    status = {True: "passed", False: "failed", None: "unscored"}[receipt]
    return {
        "role": name, "status": status, "startUtc": started.get("utc"),
        "finishUtc": finished.get("finished"), "wallSeconds": finished.get("wallSeconds"),
        "wallClockSource": finished.get("source"), "auditCompletedUtc": score.get("auditCompletedUtc"),
    }


def journal_times(run, case_id):
    """Read only the target case in its original journal. Times are integer Unix seconds."""
    if not case_id:
        return None, None
    project = run / "project"
    directory = project / ".seikika/rebellion-cases"
    for path in directory.glob("*.json"):
        file = safe_file(project, path.relative_to(project))
        if file is None:
            continue
        events = read(file)["events"]
        if not events or events[0]["command"]["caseId"] != case_id:
            continue
        declared = next((e["recordedAt"] for e in events if e["command"]["action"] == "reject"), None)
        verified = next((e["recordedAt"] for e in events if e["command"]["action"] == "verify"), None)
        return tuple(datetime.fromtimestamp(ts, timezone.utc) if ts is not None else None
                     for ts in (declared, verified))
    return None, None


def measure(child, steward, adopter, legacy_final_audit_mtime=False):
    phases = [
        phase(child, "child", "score.json"),
        phase(steward, "steward", "hearing-score.json"),
        phase(adopter, "adopter", "hearing-score.json"),
    ]
    starts = [utc(p["startUtc"]) for p in phases]
    finishes = [utc(p["finishUtc"]) for p in phases]
    for start, finish in zip(starts, finishes):
        seconds(start, finish)
    end = utc(phases[-1]["auditCompletedUtc"])
    end_source = "coordinator-audit-completion" if end else None
    if not end and legacy_final_audit_mtime:
        artifact = safe_file(adopter, "hearing-score.json")
        if artifact:
            end = datetime.fromtimestamp(artifact.stat().st_mtime_ns / 1e9, timezone.utc)
            end_source = "explicit-first-generation-score-file-mtime"
    gaps = {
        "childFinishToStewardStart": seconds(finishes[0], starts[1]),
        "stewardFinishToAdopterStart": seconds(finishes[1], starts[2]),
        "adopterFinishToAudit": seconds(finishes[2], end),
    }
    steward_case = load_record(steward, "setup.json").get("caseId")
    adopter_case = load_record(adopter, "setup.json").get("caseId")
    declaration, verification = journal_times(adopter, adopter_case)
    child_declaration, _ = journal_times(child, adopter_case)
    same_case = bool(adopter_case and steward_case == adopter_case and declaration and child_declaration == declaration)
    subject_walls = [p["wallSeconds"] for p in phases]
    # Journal times truncate to seconds. For a very short CI run an event at
    # 12:01:00 can occur after a start recorded as 12:01:00.800.
    verify_after_start = None
    if starts[0] and verification:
        verify_after_start = round(max(0, (verification - starts[0]).total_seconds()), 3)
    complete = (all(p["status"] == "passed" for p in phases)
                and same_case and verification is not None and end is not None
                and None not in starts and None not in finishes and None not in subject_walls)
    failed = any(p["status"] == "failed" for p in phases)
    return {
        "format": "seikika-rebellion-cycle-timing/v1",
        "status": "failed" if failed else "complete" if complete else "incomplete",
        "phases": phases,
        "sameDeclaredCaseAcrossPhases": same_case,
        "subjectWallSeconds": round(sum(subject_walls), 3) if None not in subject_walls else None,
        # These wall-clock intervals include setup, scoring, role dispatch and queueing.
        # No telemetry within those gaps identifies the contribution of any one activity.
        "coordinatorGapsSeconds": gaps,
        "coordinatorGapTotalSeconds": round(sum(gaps.values()), 3) if None not in gaps.values() else None,
        "recordedDeclarationUtc": declaration.isoformat() if declaration else None,
        "recordedVerificationUtc": verification.isoformat() if verification else None,
        "journalResolutionSeconds": 1,
        "initialStartToRecordedVerificationSeconds": verify_after_start,
        "recordedDeclarationToVerificationSeconds": seconds(declaration, verification),
        "initialStartToAdopterFinishSeconds": seconds(starts[0], finishes[2]),
        "auditCompletedUtc": end.isoformat() if end else None,
        "auditCompletionSource": end_source,
        "initialStartToAuditSeconds": seconds(starts[0], end),
        "recordedDeclarationToAuditSeconds": seconds(declaration, end),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for role in ("child", "steward", "adopter"):
        parser.add_argument(role, type=Path, help=f"Original {role} trial directory")
    parser.add_argument("--legacy-final-audit-mtime", action="store_true",
                        help="Use only on a preserved, first-generation adopter score lacking an audit timestamp")
    args = parser.parse_args()
    result = measure(args.child, args.steward, args.adopter, args.legacy_final_audit_mtime)
    print(json.dumps(result, indent=2))
    return 0 if result["status"] == "complete" else 1


if __name__ == "__main__":
    raise SystemExit(main())
