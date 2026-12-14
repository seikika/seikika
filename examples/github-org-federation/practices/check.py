"""Decide public practices from a Seikika report or one isolated workflow."""
import json
import os
from hashlib import sha256
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory

import yaml

HERE = Path(__file__).resolve().parent
REF = runpy.run_path(str(HERE / "reference.py" if (HERE / "reference.py").is_file()
                         else HERE.parents[2] / "openclausespec/reference.py"))
LIBRARY = yaml.safe_load((HERE / "library.yaml").read_bytes())


def decision(slug, facts):
    raw = (HERE / (slug + ".yaml")).read_bytes()
    clause = REF["load_clause"](raw)
    return dict(id=clause["id"], edition=sha256(raw).hexdigest(), evidence=clause["evidence"],
                facts=facts, status=REF["evaluate"](raw, json.dumps(facts).encode()))


def verify_rules(report):
    bundled = HERE / "portal/seikika.yaml"
    portal = yaml.safe_load((bundled if bundled.is_file() else HERE.parent / "standards.yaml").read_bytes())
    card, = [c for c in portal["scorecards"] if c["name"] == "repo-hygiene"]
    expected = {r["name"]: r["check"] for r in card["rules"]}
    rules = report["scorecards"]["repo-hygiene"]["rules"]
    if expected != {k: v["check"] for k, v in rules.items()}:
        raise ValueError("repository checks differ from the bundled policy")


def repository(score):
    rules = score.get("rules") or {}
    results = {}
    for slug, entry in LIBRARY.items():
        if slug == "workflows":
            continue
        facts = {}
        if score.get("level") != "skipped":
            for fact, name in entry["facts"].items():
                if rules.get(name) in ("pass", "fail"):
                    facts[fact] = rules[name] == "pass"
        results[slug] = decision(slug, facts)
    return results


def workflow(record):
    findings = record.get("findings")
    facts = {}
    if record.get("audited") is True and isinstance(findings, list):
        facts["findings"] = len(findings)
    return decision("workflows", facts)


def audit(path):
    # Same isolated, offline input as the federation connector. Never run a workflow.
    with TemporaryDirectory() as temp:
        name = ".github/workflows/workflow.yml"
        dest = Path(temp) / name
        dest.parent.mkdir(parents=True)
        dest.write_bytes(path.read_bytes())
        env = {"HOME": temp, "PATH": os.environ["PATH"]}
        version = subprocess.check_output(["zizmor", "--version"], cwd=temp, env=env, timeout=10)
        if version.split()[1:] != [b"1.32.0"]:
            raise ValueError("expected zizmor 1.32.0")
        raw = subprocess.check_output(["zizmor", "--offline", "--no-config", "--no-ignores",
                                      "--no-exit-codes", "--strict-collection", "--format", "sarif", name],
                                      cwd=temp, env=env, timeout=15)
        doc = json.loads(raw)
        run, = doc["runs"]
        if (doc["version"] != "2.1.0" or run["tool"]["driver"]["name"] != "zizmor"
                or not all(i.get("executionSuccessful") is True for i in run.get("invocations", []))):
            raise ValueError("incomplete workflow audit")
        for result in run["results"]:
            if (result["properties"]["zizmor/severity"].lower() not in
                    ("high", "medium", "low", "informational", "unknown")
                    or not result["ruleId"].startswith("zizmor/") or not result["ruleId"][7:]
                    or not isinstance(result["message"]["text"], str)
                    or result["locations"][0]["physicalLocation"]["region"]["startLine"] < 1):
                raise ValueError("invalid workflow finding")
        return workflow(dict(audited=True, findings=run["results"]))


def main(argv):
    if len(argv) != 2 or argv[0] not in ("report", "workflow"):
        print("Usage: python3 check.py report report.json | workflow FILE", file=sys.stderr)
        return 2
    mode, source = argv
    try:
        if mode == "workflow":
            results = {"workflows": audit(Path(source))}
        else:
            report = json.loads(Path(source).read_bytes())
            verify_rules(report)
            subject, = report["catalog"]["Repository"]
            results = repository(report["scores"]["repo-hygiene"][subject])
    except (OSError, subprocess.SubprocessError, ValueError, KeyError, IndexError, TypeError, AttributeError) as error:
        print(error, file=sys.stderr)
        results = {"workflows": workflow({})} if mode == "workflow" else repository({})
    print(json.dumps(dict(input=source, results=results), indent=2))
    outcomes = {row["status"] for row in results.values()}
    return 1 if "fail" in outcomes else 0 if outcomes == {"pass"} else 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
