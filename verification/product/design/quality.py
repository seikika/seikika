"""Observe one journey. Comparison safety remains a separate panel decision."""
import json
import os
from pathlib import Path
import re
import sys

from panel import DELIGHT, USABILITY, check, summarize, text, unique

EVIDENCE = "https://seikika.com/evidence/experience-quality/v1"


def digest(value):
    return isinstance(value, str) and re.fullmatch("[a-f0-9]{64}", value)


def quality(record):
    """Missing interaction evidence cannot be replaced by a J2 screenshot score."""
    check(set(record) <= {"current", "interactions", "benefit", "interaction_task"}, "expected one review and its evidence")
    current = record["current"]
    scores, panel, people, tasks = summarize(current)
    facts = {k: panel[k] for k in ("probes_passed", "open_major") if k in panel}
    outcomes = [status == "success" for r in current["reviews"] for status, _ in r["tasks"].values()]
    if len(people) == 3 or not all(outcomes):
        facts["tasks_completed"] = all(outcomes)
    interactions = record.get("interactions", {})
    check(isinstance(interactions, dict) and set(interactions) <= people, "unknown reviewer")
    task = record.get("interaction_task")
    if interactions or "benefit" in record:
        check(text(task) and task in tasks and "J2" in current["targets"], "freeze a J2 task")
    traces = set()
    for name, observation in interactions.items():
        check(set(observation) == {"render", "task", "trace", "action", "feedback", "recovery"}
              and observation["render"] == current["render"] and observation["task"] == task
              and digest(observation["trace"]) and observation["trace"] not in traces
              and all(text(observation[k]) for k in ("action", "feedback", "recovery")),
              f"invalid or repeated interaction for {name}")
        traces.add(observation["trace"])
    if len(traces) != 3:
        scores.pop("J2", None)
    for keys, field in ((USABILITY, "minimum_usability"), (DELIGHT, "minimum_delight")):
        observed = [scores[k] for k in keys if k in scores]
        if observed:
            facts[field] = min(observed)
    if len(scores) == len(USABILITY) + len(DELIGHT):
        facts["complete_panel"] = True
    if "J2" in scores:
        facts["interaction_median"] = scores["J2"]
    if "benefit" in record:
        benefit = record["benefit"]
        check(set(benefit) == {"render", "brief", "task", "source", "evidence", "owner", "finding", "confirmed"}
              and benefit["render"] == current["render"] and benefit["brief"] == current["brief"]
              and benefit["task"] == task and benefit["evidence"] not in traces
              and benefit["source"] in ("human", "simulation") and digest(benefit["evidence"])
              and all(text(benefit[k]) for k in ("owner", "finding")) and type(benefit["confirmed"]) is bool
              and benefit["owner"].strip().casefold() not in people,
              "invalid benefit review")
        if benefit["source"] == "human":
            facts["reader_benefit"] = benefit["confirmed"]
    return facts


if __name__ == "__main__":
    subject = os.environ.get("SEIKIKA_SUBJECT")
    data = json.loads(Path(subject or sys.argv[1]).read_bytes(), object_pairs_hook=unique)
    facts = quality(data)
    print(json.dumps(dict(predicateType=EVIDENCE, predicate=facts) if subject else facts, indent=2))
