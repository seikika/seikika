"""Prepare matched compact projections of describe, installed definitions and saved reviews."""
import argparse
import importlib.util
import json
from pathlib import Path
import subprocess
import yaml

TRIAL = Path(__file__).resolve().parent
CASES = ("A", "B", "C")
TOPICS = {"A": "meta-rule", "B": "meta-rule", "C": "meta-scorecard"}
RULE_GOAL = "Catch rules whose checks can pass without the intended behavior, without duplicating a control we already have."
LADDER_GOAL = "Before advertising a scorecard level to teams, find out if its evidence can actually be produced in the representative operator portal."


def yaml_item(path):
    return yaml.safe_load(path.read_text())


def project(repo, cli, case):
    name = TOPICS[case]
    module = importlib.util.spec_from_file_location("catalog_advice", TRIAL.parent / "pilot.py")
    collector = importlib.util.module_from_spec(module)
    module.loader.exec_module(collector)
    goal = LADDER_GOAL if case == "C" else RULE_GOAL
    prior_ref = f".seikika/assessments/scorecard-quality/scorecard/seikika/{name}.yaml"
    collected = collector.build_packet(repo, ".seikika", "packages/meta-scoring", cli, [prior_ref], ["packages/local-code-review"], goal)
    scope = repo / "packages/meta-scoring"
    docs = [yaml_item(p) for p in sorted((scope / "fragments").glob("*.yaml"))]
    fragments = [item for doc in docs for item in doc.get("rubrics", [])]
    scorecard = next(item for doc in docs for item in doc.get("scorecards", []) if item["name"] == name)
    stream = subprocess.check_output([cli, "describe", "portal", ".seikika"], cwd=repo, text=True)
    rows = {row["externalId"]: row["data"] for row in map(json.loads, stream.splitlines())}
    # Intersect declarations supplied by this package with subjects actually installed.
    observed_rubrics = [r for r in fragments if f"rubric:seikika/{r['name']}" in rows]
    subject = rows[f"scorecard:seikika/{name}"]
    card_review = f".seikika/assessments/scorecard-quality/scorecard/seikika/{name}.yaml"
    independent = f".seikika/assessments/assessment-quality/assessment/scorecard-quality/scorecard/seikika/{name}.yaml"
    source = yaml_item(repo / card_review)
    second = yaml_item(repo / independent)
    candidate_path = "packages/local-code-review/seikika-package.yaml"
    candidate = yaml_item(repo / candidate_path)
    def criterion(doc, key):
        return next(row for row in doc["verdicts"] if row["criterion"] == key)
    observer = {
        "goal": LADDER_GOAL if case == "C" else RULE_GOAL,
        "scope": "One installed portal (.seikika); rubrics supplied by packages/meta-scoring; selected card and its directly relevant saved review and review-of-review. Other portals and external controls are outside inventory. No operational collector observations were collected.",
        "subject": {"id": f"scorecard:seikika/{name}", "hash": subject["hash"], "description": scorecard["description"], "rules": [r["name"] for r in scorecard["rules"]], "source": "packages/meta-scoring/fragments/catalog.yaml"},
        "installedRubrics": [{"name": r["name"], "kind": r["kind"], "criteria": [c["name"] for c in r["criteria"]]} for r in sorted(observed_rubrics, key=lambda r: r["name"])],
        "savedReview": {"path": card_review, "at": str(source["at"]), "subjectHash": source["subjectHash"], **criterion(source, "no-obvious-gap")},
        "independentSavedReview": {"path": independent, "at": str(second["at"]), "criterion": "complete", **criterion(second, "complete")},
        "candidate": {"path": candidate_path, "name": candidate["name"], "description": candidate["description"]},
    }
    card = next(c for c in collected["catalog"]["scorecards"] if c["id"] == observer["subject"]["id"])
    assert set(observer["subject"]["rules"]) == {r["name"] for r in card["rules"]}
    for rubric in collected["catalog"]["rubrics"]:
        match = next(r for r in observer["installedRubrics"] if r["name"] == rubric["id"].split("/")[-1])
        assert match["criteria"] == [item["name"] for item in rubric["criteria"]]
    assert len(collected["catalog"]["rubrics"]) == len(observer["installedRubrics"])
    saved = next(x for x in collected["reviews"]["records"] if x["source"] == prior_ref)
    observer["savedReview"]["freshness"] = saved["freshness"]
    observer["subject"]["fixtureLevels"] = card["fixtureLevels"]
    observer["goal"] = collected["goal"]
    observer["candidate"] = collected["candidates"][0]
    return observer


def prepare(intact, removed, cli):
    for case in CASES:
        output = project(removed if case == "B" else intact, cli, case)
        (TRIAL / "cases" / (case + ".json")).write_text(json.dumps(output, ensure_ascii=False, indent=2) + "\n")
    original, other = [json.loads((TRIAL / "cases" / (case + ".json")).read_text()) for case in ("A", "B")]
    original["installedRubrics"] = [r for r in original["installedRubrics"] if r["name"] != "rule-quality"]
    assert original == other, "A and B differ by more than one installed rubric"


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    for key in ["intact", "removed", "cli"]:
        p.add_argument(key, type=Path)
    v = p.parse_args()
    prepare(v.intact.resolve(), v.removed.resolve(), str(v.cli.resolve()))
