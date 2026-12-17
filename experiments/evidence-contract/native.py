"""Narrow, offline projections for the shadow comparison. No collector or gate."""

import json
import sys
from datetime import datetime
from hashlib import sha256
from xml.etree import ElementTree


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def unique(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs), "duplicate key")
    return obj


def junit(source, status, at):
    # One Node suite, with explicit results for every planned test.
    root = ElementTree.fromstring(source)
    require(root.tag == "testsuites" and len(root) == 1, "expected one suite")
    suite = root[0]
    require(
        suite.tag == "testsuite" and len(suite) == int(suite.attrib["tests"]),
        "case count",
    )
    require(
        all(int(suite.attrib[key]) == 0 for key in ("skipped", "errors", "disabled")),
        "incomplete suite",
    )
    failed = 0
    for case in suite:
        require(case.tag == "testcase", "nested or unknown case")
        tags = [child.tag for child in case]
        require(tags in ([], ["failure"]), "unsupported case outcome")
        failed += bool(tags)
        yield (
            [suite.attrib["name"], case.attrib["classname"], case.attrib["name"]],
            not tags,
            at,
        )
    require(
        failed == int(suite.attrib["failures"]) and status == int(bool(failed)),
        "suite exit",
    )


def sarif(doc, at):
    # Inventory of reported findings only. Empty results say nothing about file coverage.
    require(doc["version"] == "2.1.0" and len(doc["runs"]) == 1, "unsupported SARIF")
    run = doc["runs"][0]
    invocations = run["invocations"]
    require(
        invocations and all(i["executionSuccessful"] is True for i in invocations),
        "scanner failure",
    )
    require(isinstance(run["results"], list), "missing results")
    for result in run["results"]:
        (location,) = result["locations"]
        loc = location["physicalLocation"]
        region = loc["region"]
        yield (
            [
                run["tool"]["driver"]["name"],
                result["ruleId"],
                loc["artifactLocation"]["uri"],
                region["startLine"],
                region["startColumn"],
            ],
            True,
            at,
        )


def lock(doc, at):
    require(
        doc["lockfileVersion"] == 3 and "" in doc["packages"], "unsupported npm lock"
    )
    for path, package in doc["packages"].items():
        if path:
            require(
                path.startswith("node_modules/") and package["version"],
                "unversioned package",
            )
            yield [path, package["version"]], True, at


def actions(doc, subject):
    runs = doc["workflow_runs"]
    require(len(runs) == doc["total_count"], "partial page")
    for run in runs:
        require(run["head_sha"] == subject, "wrong revision")
        require(
            run["status"] == "completed"
            and run["conclusion"] in ("success", "failure"),
            "unknown result",
        )
        observed = datetime.strptime(run["updated_at"], "%Y-%m-%dT%H:%M:%S%z")
        yield (
            [run["workflow_id"], run["id"], run["run_attempt"]],
            run["conclusion"] == "success",
            int(observed.timestamp()),
        )


def normalize(kind, source, captured, subject, status=None):
    if kind == "junit":
        facts = junit(source, status, captured)
    else:
        doc = json.loads(source, object_pairs_hook=unique)
        if kind == "actions":
            facts = actions(doc, subject)
        else:
            facts = {"lock": lock, "sarif": sarif}[kind](doc, captured)
    rows = {}
    for identity, indicator, at in facts:
        key = json.dumps(identity, separators=(",", ":"), ensure_ascii=False).encode()
        name = sha256(key).hexdigest()
        require(name not in rows, "duplicate identity")
        rows[name] = {"id": name, "value": 100 if indicator else 0, "at": at}
    provenance = {"artifact": sha256(source.encode()).hexdigest()}
    if kind == "junit":
        provenance["exit"] = str(status)
    return {"rows": list(rows.values()), "extensions": provenance}


if __name__ == "__main__":
    try:
        print(json.dumps(normalize(**json.load(sys.stdin))))
    except (ValueError, TypeError, KeyError, ElementTree.ParseError) as error:
        sys.exit(str(error))
