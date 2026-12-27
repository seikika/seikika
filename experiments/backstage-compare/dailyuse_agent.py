#!/usr/bin/env python3
"""The daily-use benchmark's agent channel: a coding agent plays one role and answers that role's
tasks through the product's agent surface (Seikika's MCP endpoint; Backstage's catalog REST API).
This script does not spawn the agents — the orchestrator does that — it provides the three pieces the
orchestration needs:

  serve <arm> <week-dir> [port]   start the arm, load the week, print READY + base URL + token,
                                  then stay up until killed (so an agent can query it live).
  questions <week-dir> <role>     print the role's questions as JSON, WITHOUT answers (the brief).
  grade <week-dir> <answers.json> grade an agent's {id: answer} map against ground truth; print
                                  per-task correctness and a summary.

The grader is the same ground truth the deterministic channel uses (dailyuse_truth.py), so an agent
is scored on whether it got the real answer, never on whether it sounds confident."""
import json
import sys
import time
from pathlib import Path

import measure
from dailyuse import BackstageDU, SeikikaDU, grade
from dailyuse_truth import load as load_org
from dailyuse_truth import tasks as build_tasks

HERE = Path(__file__).resolve().parent


def serve(arm_name, week, port):
    arm = {"seikika": SeikikaDU, "backstage": BackstageDU}[arm_name]()
    if port:
        arm.port = int(port)
    arm.log = open(f"/tmp/du-agent-{arm_name}-{week.name}.log", "w")
    org = load_org(week)
    n = len(org["components"])
    proc = arm.start(week)
    if not measure.wait(arm.ready, 300, proc):
        raise SystemExit(f"{arm_name}: not ready")
    arm.load(week)
    if not measure.wait(lambda: arm.loaded(n), 900):
        raise SystemExit(f"{arm_name}: catalog not fully readable")
    time.sleep(1)
    print(json.dumps({"ready": True, "arm": arm_name, "week": week.name,
                      "base": arm.base, "components": n,
                      "token": measure.TOKEN, "pid": proc.pid}), flush=True)
    try:
        while proc.poll() is None:
            time.sleep(2)
    finally:
        measure.kill_tree(proc.pid)


def questions(week, role):
    org = load_org(week)
    qs = [{"id": t["id"], "role": t["role"], "question": t["question"], "type": t["type"]}
          for t in build_tasks(org) if t["role"] == role and not t["id"].startswith("canview-")]
    print(json.dumps(qs, indent=2))


def grade_answers(week, answers_path):
    org = load_org(week)
    tmap = {t["id"]: t for t in build_tasks(org)}
    answers = json.loads(Path(answers_path).read_text())
    rows, correct, wrong = [], 0, 0
    for tid, got in answers.items():
        task = tmap.get(tid)
        if not task:
            rows.append({"id": tid, "ok": None, "note": "unknown task id"})
            continue
        ok = grade(task, got)
        if ok is True:
            correct += 1
        elif ok is False:
            wrong += 1
        rows.append({"id": tid, "role": task["role"], "type": task["type"],
                     "expected": task["answer"], "got": got, "ok": ok})
    print(json.dumps({"week": week.name, "answered": len(answers),
                      "correct": correct, "wrong": wrong, "rows": rows}, indent=2))


def main():
    cmd = sys.argv[1]
    if cmd == "serve":
        serve(sys.argv[2], Path(sys.argv[3]), sys.argv[4] if len(sys.argv) > 4 else None)
    elif cmd == "questions":
        questions(Path(sys.argv[2]), sys.argv[3])
    elif cmd == "grade":
        grade_answers(Path(sys.argv[2]), sys.argv[3])
    else:
        raise SystemExit("usage: dailyuse_agent.py serve|questions|grade ...")


if __name__ == "__main__":
    main()
