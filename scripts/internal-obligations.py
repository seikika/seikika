#!/usr/bin/env python3
"""Join Seikika's internal report, assessment check and portal description at one revision."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path


def scope(entity):
    """The self-portal also describes the two example portals."""
    subject = entity.split("/", 1)[1] if entity.startswith(("finding:", "assessment:")) else entity
    prefix = subject.split("/", 1)[0].split("#", 1)[0]
    kind, _, portal = prefix.partition(":")
    if kind in {"portal", "rule", "scorecard", "kind", "field", "connector", "rubric", "track", "campaign"}:
        if portal in {"acme", "repo"}:
            return "example"
    return "internal"


def responsibility(card, entity, rule, status):
    if status == "unknown":
        return "collect evidence"
    if status == "waived":
        return "monitor exception"
    if scope(entity) == "example":
        return "repair example"
    if card == "meta-voice" or (card == "review-portal" and rule == "no-open-findings"):
        return "governance"
    if card.startswith("review-") or card in {"meta-assessment", "meta-finding"}:
        return "review evidence"
    if card.startswith("meta-") or card == "health-campaign":
        return "standard design"
    return "implementation"


def measurements(scores, cards, rules):
    counts, skipped, outstanding = Counter(), Counter(), []
    for card, rows in scores.items():
        for entity, row in rows.items():
            if row["level"] == "skipped":
                skipped[card] += 1
                continue
            for name, state in row["rules"].items():
                definition = rules[card, name]
                if state not in {"pass", "fail", "waived", "unknown"}:
                    raise ValueError(f"Unexpected outcome {state} for {card}/{name}")
                counts[state] += 1
                if state != "pass":
                    outstanding.append(dict(
                        card=card, entity=entity, rule=name, outcome=state, scope=scope(entity),
                        owner=cards[card]["owner"], action=responsibility(card, entity, name, state),
                        evidence=row.get("evidence", {}).get(name, []),
                        fix=definition["definition"].get("fix"),
                    ))
    return counts, skipped, outstanding


def judgments(check, rubrics, owner):
    if check["invalid"] or set(check["rubrics"]) != set(rubrics):
        raise ValueError("Resolve invalid assessments or mismatched rubric lists before counting")
    reviews = []
    seen = set()
    for rubric, subjects in check["rubrics"].items():
        for row in subjects:
            key = (rubric, row["entity"])
            if key in seen or row["state"] not in {"fresh", "stale", "missing"}:
                raise ValueError(f"Duplicate or unexpected assessment {key}")
            seen.add(key)
            origin = "missing" if row["state"] == "missing" else "local"
            if row.get("packageReview"):
                origin = "package"
            reviews.append(dict(row, rubric=rubric, origin=origin, scope=scope(row["entity"]),
                                owner=owner, criteria=len(rubrics[rubric]["criteria"])))
    return reviews


def inventory(report, check, description):
    if report["format"] != "seikika-report/v1" or report["portal"] != "seikika" or report["fixtures"]:
        raise ValueError("Expected a live internal report")
    groups = {}
    for record in description:
        data = record["data"]
        if record["kind"] in {"portal", "scorecard", "rule", "rubric", "track", "campaign"}:
            group = groups.setdefault(record["kind"], {})
            key = (data["scorecard"], data["name"]) if record["kind"] == "rule" else data["name"]
            if key in group:
                raise ValueError(f"Duplicate definition {key}")
            group[key] = data
    cards = groups["scorecard"]
    if set(cards) != set(report["scores"]):
        raise ValueError("Scorecard inventory and report differ")
    counts, skipped, outstanding = measurements(report["scores"], cards, groups["rule"])
    rubrics = groups["rubric"]
    reviews = judgments(check, rubrics, groups["portal"]["seikika"]["owner"])
    for name, spec in rubrics.items():
        sources = Counter(r["origin"] for r in reviews if r["rubric"] == name)
        if (sources["local"], sources["package"]) != (spec["assessments"], spec["packageAssessments"]):
            raise ValueError(f"Check and description disagree about usage of {name}")
    summary = dict(
        revision=report["sourceRevision"], skippedConnectors=report["skippedConnectors"],
        definitions={k: len(v) for k, v in groups.items()}, outcomes=counts,
        skippedAssignments=sum(skipped.values()), actions=Counter(r["action"] for r in outstanding),
        reviewStates=Counter(r["state"] for r in reviews),
        freshVerdicts=Counter(r["verdict"] for r in reviews if r["state"] == "fresh"),
        reviewSources=Counter(r["origin"] for r in reviews),
        localRefreshVerdicts=sum(r["refreshVerdicts"] for r in rubrics.values()),
        inheritedVerdicts=sum(r.get("packageAssessments", 0) * len(r["criteria"]) for r in rubrics.values()),
        missingVerdicts=sum(r["criteria"] for r in reviews if r["origin"] == "missing"),
        exampleReviews=sum(r["scope"] == "example" for r in reviews),
    )
    return dict(summary=summary, outstanding=outstanding, reviews=reviews, skippedByCard=skipped,
                campaigns=report["campaigns"], coverage=report.get("coverage", {}))


def compare(previous, current):
    """A missing row never demonstrates resolution. Separate inherited changes from local work."""
    old = {(r["rubric"], r["entity"]): r for r in previous["reviews"]}
    new = {(r["rubric"], r["entity"]): r for r in current["reviews"]}
    changes = []
    for rubric, entity in sorted(old.keys() | new.keys()):
        key = rubric, entity
        before, after = old.get(key), new.get(key)

        def status(row):
            if not row:
                return ["absent"]
            return [row["origin"], row["state"], row.get("verdict"), row.get("failing"), row.get("unsure")]

        if status(before) != status(after):
            changes.append(dict(rubric=rubric, entity=entity, before=status(before), after=status(after)))
    return dict(previousRevision=previous["summary"]["revision"], changes=changes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("assessments", type=Path)
    parser.add_argument("description", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--previous", type=Path, help="compare review sources and judgments with an earlier inventory")
    args = parser.parse_args()
    inputs = [path.read_bytes() for path in (args.report, args.assessments, args.description)]
    data = inventory(json.loads(inputs[0]), json.loads(inputs[1]), map(json.loads, inputs[2].splitlines()))
    data["summary"]["inputs"] = dict(zip(("report", "assessments", "description"),
                                         (sha256(raw).hexdigest() for raw in inputs), strict=True))
    if args.previous:
        data["comparison"] = compare(json.loads(args.previous.read_text()), data)
    args.output.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")
    print(json.dumps(data["summary"], indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
