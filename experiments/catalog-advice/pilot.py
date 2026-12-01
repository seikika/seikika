"""Collect a bounded catalog-advice packet from one portal. Requires PyYAML and jsonschema."""

import argparse
import hashlib
import json
import shutil
import subprocess
import sys
from pathlib import Path

from jsonschema import Draft202012Validator
import yaml


ASSESSMENT_SCHEMA = Path(__file__).resolve().parents[2] / "crates/seikika-model/schema/assessment.schema.json"


def document(path):
    value = yaml.safe_load(path.read_text())
    if not isinstance(value, dict):
        raise ValueError(f"expected a YAML object in {path}")
    return value


def relative(repo, path):
    return path.resolve().relative_to(repo.resolve()).as_posix()


def inventory(repo, package):
    root = (repo / package).resolve()
    manifest = root / "seikika-package.yaml"
    spec = document(manifest)
    files = {}
    for pattern in spec["fragments"]:
        matches = sorted(root.glob(pattern))
        if not matches:
            raise ValueError(f"package fragment pattern matched nothing: {package}/{pattern}")
        for file in matches:
            files[relative(repo, file)] = document(file)
    items = {}
    for kind in ("scorecards", "rubrics"):
        items[kind] = {}
        for source, fragment in files.items():
            for item in fragment.get(kind, []):
                name = item["name"]
                if name in items[kind]:
                    raise ValueError(f"duplicate package declaration: {kind}/{name}")
                items[kind][name] = (source, item)
    return spec, relative(repo, manifest), items


def compact_review(repo, path, doc, state, include_positive):
    verdicts = doc.get("verdicts", [])
    item = {
        "subject": doc["entity"], "rubric": doc["rubric"], "source": relative(repo, path),
        "at": str(doc.get("at", "")), "freshness": state,
        "passes": [v["criterion"] for v in verdicts if v.get("verdict") == "pass"],
        "findings": [{k: v[k] for k in ("criterion", "verdict", "reason", "suggestion") if k in v}
                     for v in verdicts if v.get("verdict") != "pass"],
    }
    if include_positive:
        item["passingReasons"] = {v["criterion"]: v.get("reason") for v in verdicts if v.get("verdict") == "pass"}
    return item


def freshness(doc, live, current_rubric):
    if live is None:
        state = "subject-absent"
    elif not live.get("hash") or not doc.get("subjectHash"):
        state = "unverified"
    elif doc["subjectHash"] != live["hash"]:
        state = "stale"
    elif not doc.get("rubricHash") or not current_rubric:
        state = "rubric-unverified"
    elif doc["rubricHash"] != current_rubric:
        state = "stale"
    else:
        state = "hashes-match"
    return state


def build_packet(repo, portal, scope_package, cli, reviews=(), candidates=(), goal=None):
    repo = Path(repo).resolve()
    portal_path = (repo / portal).resolve()
    manifest = portal_path / "seikika.yaml" if portal_path.is_dir() else portal_path
    portal_name = document(manifest)["portal"]["name"]
    portal_ref = relative(repo, portal_path)
    spec, source, selected = inventory(repo, scope_package)
    if any("${" in name for group in selected.values() for name in group):
        raise ValueError("scoped package uses parameterized identifiers; supply a package with literal identifiers")
    # describe portal resolves includes and bindings. It reads live results only with --results.
    cmd = [str(cli), "describe", "portal", portal_ref]
    run = subprocess.run(cmd, cwd=repo, text=True, capture_output=True, check=True)
    records = {}
    for line in run.stdout.splitlines():
        raw = json.loads(line)
        if raw.get("kind") not in ("scorecard", "rule", "rubric"):
            continue
        data = raw["data"]
        if data["portal"] != portal_name:
            raise ValueError(f"unexpected portal in single-portal inventory: {data['portal']}")
        if raw["externalId"] in records:
            raise ValueError(f"duplicate described entity: {raw['externalId']}")
        records[raw["externalId"]] = data

    scored = {}
    absent = []
    cards = []
    for name, (file, _template) in selected["scorecards"].items():
        subject = f"scorecard:{portal_name}/{name}"
        prefix = f"rule:{portal_name}/{name}/"
        if subject not in records:
            absent.append(subject)
            continue
        card = records[subject]
        scored[subject] = card
        rules = []
        for entity, row in records.items():
            if entity.startswith(prefix):
                scored[entity] = row
                rules.append({"name": row["name"], "level": row["level"],
                              "testedOutcomes": row.get("testedOutcomes"), "fixture": row.get("fixture")})
        cards.append({"id": subject, "selectorTemplate": file, "kind": card["kind"], "levels": card["levels"],
                      "fixtureLevels": card.get("fixtureLevels"), "rules": rules})
    rubrics = []
    for name, (file, template) in selected["rubrics"].items():
        subject = f"rubric:{portal_name}/{name}"
        if subject not in records:
            absent.append(subject)
            continue
        r = records[subject]
        rubrics.append({"id": subject, "selectorTemplate": file, "kind": r["kind"],
                        "criteria": [{"name": key} for key in r["criteria"]],
                        "selectorTemplateQuestions": {c["name"]: c.get("question") for c in template["criteria"]}})

    definitions = {f"rule:{portal_name}/{n}/" for n in selected["scorecards"]}
    target_cards = {f"scorecard:{portal_name}/{n}" for n in selected["scorecards"]}
    saved = []
    observed = set()
    review_files = set()
    explicit_files = set()
    for location in reviews:
        folder = (repo / location).resolve()
        if folder.is_file():
            review_files.add(folder)
            explicit_files.add(folder)
        elif folder.is_dir():
            review_files.update(p for p in folder.rglob("*") if p.suffix in {".yaml", ".yml", ".json"})
        else:
            raise ValueError(f"requested review input does not exist: {location}")
    validator = Draft202012Validator(document(ASSESSMENT_SCHEMA))
    seen = {}
    diagnostics = []
    for path in sorted(review_files):
        source_path = relative(repo, path)
        try:
            d = document(path)
            if "at" in d:
                d["at"] = str(d["at"])  # YAML readers may decode ISO dates to date objects.
            problem = next(validator.iter_errors(d), None)
            if problem:
                field = ".".join(map(str, problem.path)) or "document"
                raise ValueError(f"{field} violates {problem.validator} in the assessment schema")
        except (OSError, ValueError, yaml.YAMLError) as error:
            if path in explicit_files:
                raise ValueError(f"invalid assessment {source_path}: {error}") from error
            diagnostics.append({"source": source_path, "reason": str(error)})
            continue
        subject = d.get("entity", "")
        # Descendant assessments carry past peer observations about a selected
        # review. The catalog command supplies no content hash for those subjects.
        nested = subject.startswith("assessment:")
        target = subject.split("/", 1)[-1] if nested else subject
        if target not in target_cards and not any(target.startswith(prefix) for prefix in definitions):
            continue
        if nested and path not in explicit_files:
            continue
        rubric = d["rubric"]
        policy = records.get(f"rubric:{portal_name}/{rubric}")
        if policy is not None:
            actual = sorted(row["criterion"] for row in d["verdicts"])
            if actual != sorted(policy["criteria"]):
                message = "verdict criteria must cover the effective rubric exactly once"
                if path in explicit_files:
                    raise ValueError(f"invalid assessment {source_path}: {message}")
                diagnostics.append({"source": source_path, "reason": message})
                continue
        key = (subject, rubric)
        if key in seen:
            raise ValueError(f"duplicate assessment {key} in {seen[key]} and {source_path}")
        seen[key] = source_path
        canonical = "rule-quality" if target.startswith("rule:") else "scorecard-quality"
        live = scored.get(subject)
        if rubric != ("assessment-quality" if nested else canonical):
            state = "different-rubric"
        elif policy is None:
            state = "rubric-unobserved"
        elif policy.get("kind") != {"assessment": "Assessment", "rule": "Rule", "scorecard": "Scorecard"}[subject.partition(":")[0]]:
            state = "rubric-kind-mismatch"
        elif nested:
            source_rubric = subject.split("/", 1)[0].removeprefix("assessment:")
            state = "subject-hash-unobserved" if source_rubric == canonical else "different-reviewed-rubric"
        else:
            state = freshness(d, live, live.get("reviewRubricHash") if live else None)
            observed.add(subject)
        saved.append(compact_review(repo, path, d, state, path in explicit_files))

    def portal_name_match(kind, name):
        if "${" in name:
            return {"state": "unknown-parameter-binding"}
        subject = f"{kind}:{portal_name}/{name}"
        return {"state": "present" if subject in records else "absent", "id": subject}

    options = []
    for candidate in candidates:
        package, manifest_ref, declared = inventory(repo, candidate)
        options.append({"name": package["name"], "version": package.get("version"), "source": manifest_ref,
                        "description": package.get("description"),
                        "evidence": "Package template declarations; exact names compared across this whole portal. Package attribution and operational behavior are unverified.",
                        "scorecards": [{"name": n, "templateSource": f, "portalNameMatch": portal_name_match("scorecard", n), "rules": [r["name"] for r in d.get("rules", [])]}
                                       for n, (f, d) in declared["scorecards"].items()],
                        "rubrics": [{"name": n, "templateSource": f, "portalNameMatch": portal_name_match("rubric", n), "criteria": [c["name"] for c in d.get("criteria", [])]}
                                    for n, (f, d) in declared["rubrics"].items()]})
    return {
        "goal": goal, "scope": {"portal": portal_name, "portalInput": portal_ref, "scopePackage": spec["name"],
                                 "packageInput": source, "selection": "Exact-name selection from the effective portal. Package attribution is unverified. Selector template paths and questions describe the reference package, not the origin or effective wording of a matched record.",
                                 "command": ["seikika", *cmd[1:]], "inventorySha256": hashlib.sha256(run.stdout.encode()).hexdigest(),
                                 "reviewDetail": "Files include all reasons. Directories summarize passing criteria, preserve findings, and omit reviews of reviews.",
                                 "liveResults": "unobserved", "reviewInputs": list(map(str, reviews)),
                                 "reviewCoverage": "Coverage requires a schema-shaped direct record on the canonical rubric with its current criteria exactly once. Hash match is not substantive validation."},
        "catalog": {"scorecards": cards, "rubrics": rubrics, "absentFromPortal": absent},
        "reviews": {"input": "supplied" if reviews else "unobserved", "records": saved, "skippedInputs": diagnostics,
                    "noSavedReviewInSuppliedInputs": sorted(scored.keys() - observed) if reviews else None},
        "candidates": options,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=Path("."))
    parser.add_argument("--portal", required=True)
    parser.add_argument("--scope-package", required=True)
    parser.add_argument("--cli", default=shutil.which("seikika") or "seikika")
    parser.add_argument("--reviews", action="append", default=[], help="explicit assessment directory or file")
    parser.add_argument("--candidate", action="append", default=[], dest="candidates", help="candidate package directory")
    parser.add_argument("--goal")
    parser.add_argument("--output", type=Path)
    args = vars(parser.parse_args())
    output = args.pop("output")
    try:
        packet = build_packet(**args)
    except subprocess.CalledProcessError as e:
        parser.exit(2, f"describe portal failed ({e.returncode}): {e.stderr}\n")
    except (OSError, KeyError, ValueError, yaml.YAMLError) as e:
        parser.exit(2, f"could not collect catalog evidence: {e}\n")
    encoded = json.dumps(packet, separators=(",", ":"), ensure_ascii=False) + "\n"
    if output:
        output.write_text(encoded)
    else:
        sys.stdout.write(encoded)


if __name__ == "__main__":
    main()
