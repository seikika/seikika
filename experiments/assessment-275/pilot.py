"""Replay four historical contracts through the real #282 CLI and workspace connector.

Requires PyYAML, Git objects for the fixed revisions, and both pinned Rust binaries.
Pass --raw to retain every CLI command, stdout and stderr outside the checkout.
All assessments are experimental copies. Synthetic pin updates simulate a review
decision to test the mechanism; they provide no new security assurance.
"""

import argparse
import json
from pathlib import Path
import subprocess
import tempfile

import yaml


HISTORY = "8b906edfcd096f42a8731dd3ae0fd0c96f55b8bc"
BEFORE_BLOB = "eff249398333e3faeb7bc124ec6a708142233819"
AUTHZ = "crates/seikika-api/tests/authz.rs"
RUBRIC = "testing-contract-quality"
FIELDS = ["specification", "implementation", "tests", "fixtures", "ci"]


def dump(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2, default=str) + "\n")


def blob(repo, obj):
    return subprocess.check_output(["git", "-C", str(repo), "cat-file", "-p", obj])


def setup(repo, root):
    def historical(path):
        return blob(repo, HISTORY + ":" + path)

    contracts = [row for row in yaml.safe_load(historical(".seikika/testing/contracts.yaml"))
                 if row["id"].startswith("product-security-")]
    assert len(contracts) == 4
    paths = set()
    for row in contracts:
        for f in FIELDS:
            values = row[f] if isinstance(row[f], list) else [row[f]]
            paths.update(item.split("#")[0] for item in values)
    for path in paths:
        target = root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(historical(path))
    dump(root / "contracts.yaml", contracts)
    docdir = "assessments/" + RUBRIC + "/testing-contract"
    for row in contracts:
        path = docdir + "/" + row["id"] + ".yaml"
        dump(root / path, yaml.safe_load(historical(".seikika/" + path)))
    standard = yaml.safe_load(historical(".seikika/standards/testing.yaml"))
    assessment = yaml.safe_load(historical("packages/meta-scoring/fragments/assessments.yaml"))["kinds"][0]
    # The package also computes review-of-review fields. This isolated portal
    # exposes only the contract relationship; leave those unrelated fields out.
    assessment["fields"] = {k: v for k, v in assessment["fields"].items() if "computed" not in v}
    assessment["relations"] = {"assessesTestingContract": {"to": "TestingContract", "many": False}}
    assessment["map"][0]["relations"] = {"assessesTestingContract": "[record.entity]"}
    standard["kinds"].append(assessment)
    standard["scorecards"] = [r for r in standard["scorecards"] if r["name"] == "review-testing"]
    standard["scorecards"][0].pop("track")  # The historical classification is outside this portal.
    source = {"kind": "testing-contract", "globs": ["contracts.yaml"], "paths": FIELDS,
              "hashPaths": FIELDS, "ci": ["tests"]}

    def connector(name, kind, **config):
        return {"name": name, "package": "builtin:workspace", "runtime": "in-image",
                "config": {"root": ".", "crates": False, "lastChange": False, **config},
                "records": [kind], "refresh": {kind: ["external_ids"]}, "freshness": {kind: "5m"}}

    standard.update({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "pilot", "title": "Security contract replay", "owner": "group:maintainers", "seikika": "0.1"},
        "connectors": [
            connector("workspace", "testing-contract", data=[source]),
            connector("meta-assessments", "assessment", assessments=["assessments/**/*.yaml"],
                      assessmentManifest="seikika.yaml"),
        ],
    })
    standard["rubrics"][0]["lifecycle"] = {"draft": "advisory"}
    dump(root / "seikika.yaml", standard)
    return standard, sorted((root / docdir).glob("*.yaml"))


def replay(root, args):
    standard, docs = setup(args.repo, root)
    criteria = standard["rubrics"][0]["criteria"]
    original = (root / AUTHZ).read_bytes()
    # The intermediate blob was not committed. Restore its single changed test
    # region from two reachable revisions and verify the result before replay.
    early = blob(args.repo, "b4dd7aebc254a43a188c4d5581352fa67bb8f065:" + AUTHZ).splitlines(keepends=True)
    late = original.splitlines(keepends=True)
    prev = b"".join(late[:110] + early[100:139] + late[187:])
    assert subprocess.check_output(["git", "hash-object", "--stdin"], input=prev).decode().strip() == BEFORE_BLOB
    original_guidance = criteria[1]["guidance"]
    results = {}
    index = 0

    def invoke(*command, expected=(0,)):
        nonlocal index
        run = subprocess.run([args.cli, *command], cwd=root, capture_output=True, text=True)
        index += 1
        if args.raw:
            dump(args.raw / f"{index:03d}.json", {"args": command, "exit": run.returncode,
                                                  "stdout": run.stdout, "stderr": run.stderr})
        if run.returncode not in expected:
            raise RuntimeError((command, run.returncode, run.stderr, run.stdout[:800]))
        return run.returncode, json.loads(run.stdout)

    def brief(path):
        return invoke("assess", "brief", json.loads(path.read_text())["entity"], "--portal", ".", "-o", "json")[1]

    def renew(paths, selected=None, headers=False):
        for p in paths:
            doc = json.loads(p.read_text())
            b = brief(p)
            hashes = {r["name"]: r["inputHash"] for r in b["rubric"]["criteria"]}
            for row in doc["verdicts"]:
                if selected is None or row["criterion"] in selected:
                    row["inputHash"] = hashes[row["criterion"]]
            if headers:
                for k in ["subjectHash", "rubricHash"]:
                    doc[k] = b[k]
            dump(p, doc)

    def inspect(label):
        _, plan = invoke("lifecycle", "plan", "--at", "draft", "-o", "json")
        check, _ = invoke("assess", "check", ".", "--require-fresh", "-o", "json", expected=(0, 1))
        _, failures = invoke("report", "-o", "failures")
        due = {}
        for row in plan["obligations"]:
            if row["state"] != "current":
                due.setdefault(row["entity"].split("product-security-")[1], []).append(row["criterion"])
        # This is the actual review-testing rule evaluated against workspace assessment records.
        stale = sorted(r["entity"].split("product-security-")[1] for r in failures
                       if r["scorecard"] == "review-testing" and r["rule"] == "current-review")
        results[label] = {"obligations": len(plan["obligations"]), "due": due, "assessCheckExit": check,
                          "scorecardCurrentReviewFailures": stale}
        assert len(plan["obligations"]) == 12

    def count(stage):
        return sum(map(len, results[stage]["due"].values()))

    inspect("legacy-unpinned")
    assert count("legacy-unpinned") == 12
    renew(docs, headers=True)
    inspect("baseline")
    assert count("baseline") == 0 and not results["baseline"]["scorecardCurrentReviewFailures"]
    assert brief(next(p for p in docs if "deployment" in p.name))["subjectHash"] == "374e923320b3"
    (root / "unrelated.md").write_text("Changed outside every contract.\n")
    inspect("unrelated")
    assert results["baseline"] == results["unrelated"]
    (root / AUTHZ).write_bytes(prev)
    inspect("shared-file")
    assert count("shared-file") == 9
    assert brief(next(p for p in docs if "deployment" in p.name))["subjectHash"] == "2259fb81e6b3"
    changed = [p for p in docs if "isolation" not in p.name]
    renew(changed, {"meaningful-oracles"})
    inspect("one-of-three-renewed")
    assert count("one-of-three-renewed") == 6
    renew(changed)
    inspect("all-rows-renewed-headers-old")
    assert count("all-rows-renewed-headers-old") == 0
    assert len(results["all-rows-renewed-headers-old"]["scorecardCurrentReviewFailures"]) == 3
    assert results["all-rows-renewed-headers-old"]["assessCheckExit"] == 0

    renew(changed, headers=True)
    inspect("all-rows-and-headers-renewed")
    assert count("all-rows-and-headers-renewed") == 0
    assert not results["all-rows-and-headers-renewed"]["scorecardCurrentReviewFailures"]

    (root / AUTHZ).write_bytes(original)
    renew(docs, headers=True)
    criteria[1]["guidance"] = original_guidance + " Identify the expected result."
    dump(root / "seikika.yaml", standard)
    inspect("one-criterion-wording")
    assert count("one-criterion-wording") == 4
    renew(docs, {"meaningful-oracles"})
    inspect("one-criterion-renewed-headers-old")
    assert count("one-criterion-renewed-headers-old") == 0

    criteria[1]["guidance"] = original_guidance
    dump(root / "seikika.yaml", standard)
    renew(docs, headers=True)
    old = b"assert_eq!(fresh.status(), 404);"
    assert original.count(old) == 1
    weakened = original.replace(old, b"let _ = fresh.status();")
    (root / AUTHZ).write_bytes(weakened)
    inspect("hash-weakened-oracle")
    assert count("hash-weakened-oracle") == 9
    (root / AUTHZ).write_bytes(original)
    criteria[1]["evidenceFields"] = ["tests"]  # Deliberately unsafe negative control.
    dump(root / "seikika.yaml", standard)
    renew(docs, headers=True)
    (root / AUTHZ).write_bytes(weakened)
    inspect("path-only-weakened-oracle")
    assert count("path-only-weakened-oracle") == 6
    assert all("meaningful-oracles" not in row for row in results["path-only-weakened-oracle"]["due"].values())
    print(json.dumps(results, indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--raw", type=Path)
    args = parser.parse_args()
    args.cli = args.cli.resolve()
    args.repo = args.repo.resolve()
    if args.raw:
        args.raw = args.raw.resolve()
    with tempfile.TemporaryDirectory(prefix="assessment-275-") as tmp:
        replay(Path(tmp), args)


if __name__ == "__main__":
    main()
