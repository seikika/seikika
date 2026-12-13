"""Aggregate independent design judgments. Never infer a reviewer's verdict from UI metrics."""
import json
import os
from pathlib import Path
import re
from statistics import median
import sys

USABILITY = tuple(f"U{i}" for i in range(1, 11))
DELIGHT = tuple(f"J{i}" for i in range(1, 5))
DIMENSIONS = USABILITY + DELIGHT
EVIDENCE = "https://seikika.com/evidence/design-panel/v1"


def check(condition, message):
    if not condition:
        raise ValueError(message)


def unique(pairs):
    check(len(pairs) == len(dict(pairs)), "duplicate field")
    return dict(pairs)


def text(s):
    return isinstance(s, str) and bool(s.strip())


def summarize(panel):
    check(set(panel) == {"brief", "render", "targets", "probes", "reviews"}, "invalid round")
    for key in ("brief", "render"):
        check(re.fullmatch("[0-9a-f]{64}", panel[key]), f"expected a SHA-256 digest for {key}")
    targets = panel["targets"]
    check(isinstance(targets, list) and targets and len(set(targets)) == len(targets)
          and set(targets) <= set(DIMENSIONS), "choose distinct review targets")
    facts = {}
    if panel["probes"] is not None:
        check(type(panel["probes"]) is bool, "expected probe verdict or null")
        facts["probes_passed"] = panel["probes"]
    reviews = panel["reviews"]
    check(isinstance(reviews, list) and len(reviews) <= 3, "expected one panel of three")
    people, major, tasks = set(), 0, None
    for review in reviews:
        check(set(review) == {"reviewer", "ratings", "tasks", "findings", "opportunities"}, "invalid review")
        name = review["reviewer"]
        check(text(name) and name.strip().casefold() not in people, "need distinct reviewers")
        people.add(name.strip().casefold())
        check(isinstance(review["ratings"], dict) and set(review["ratings"]) <= set(DIMENSIONS), "unknown dimension")
        for score, citation in review["ratings"].values():
            check(type(score) is int and 0 <= score <= 4 and text(citation), "expected 0–4 and a citation")
        answers = review["tasks"]
        check(isinstance(answers, dict) and 3 <= len(answers) <= 6, "expected three to six tasks")
        if tasks is None:
            tasks = set(answers)
        check(set(answers) == tasks and all(text(k) for k in tasks), "different tasks")
        for status, evidence in answers.values():
            check(status in ("success", "partial", "fail") and text(evidence), "missing task evidence")
        check(isinstance(review["findings"], list), "missing findings")
        for severity, finding in review["findings"]:
            check(type(severity) is int and 1 <= severity <= 4 and text(finding), "invalid finding")
            major += severity >= 3
        ideas = review["opportunities"]
        check(isinstance(ideas, list) and len(ideas) == 3 and all(map(text, ideas)), "give three delight opportunities")
    scores = {}
    if major or len(people) == 3:
        facts["open_major"] = major
    if len(people) == 3:
        for key in DIMENSIONS:
            if all(key in r["ratings"] for r in reviews):
                scores[key] = median(r["ratings"][key][0] for r in reviews)
        if len(scores) == len(DIMENSIONS):
            facts.update(usability_dimensions=len(USABILITY), delight_dimensions=len(DELIGHT))
    return scores, facts, people, tasks


def assess(record):
    check(set(record) in ({"current"}, {"current", "previous"}), "expected current and optional previous")
    current = record["current"]
    scores, facts, people, tasks = summarize(current)
    declines = None
    if "previous" in record:
        prior = record["previous"]
        before, _, prior_people, prior_tasks = summarize(prior)
        comparable = (current["brief"] == prior["brief"] and tasks == prior_tasks
                      and set(current["targets"]) == set(prior["targets"]) and not people & prior_people
                      and len(scores) == len(before) == len(DIMENSIONS))
        if comparable:
            declines = [k for k in current["targets"] if scores[k] < before[k]]
            facts["targeted_declines"] = len(declines)
    return dict(medians=scores, declines=declines, facts=facts)


if __name__ == "__main__":
    # A verifier supplies an immutable subject. A local reader can inspect medians directly.
    subject = os.environ.get("SEIKIKA_SUBJECT")
    path = Path(subject) if subject else Path(sys.argv[1])
    result = assess(json.loads(path.read_bytes(), object_pairs_hook=unique))
    print(json.dumps(dict(predicateType=EVIDENCE, predicate=result["facts"]) if subject else result, indent=2))
