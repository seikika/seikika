"""Open replay of AWS S3 inventory. Run only against a disposable local Neo4j."""

from collections import Counter
from importlib import metadata
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import time
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def grade(expected, rows):
    return bool(expected) and sorted(rows) == sorted(expected)


def controls():
    truth = [("123", "a", "us-east-1"), ("456", "b", "us-west-2")]
    checks = {
        "wrongAccount": grade(truth, [("456", "a", "us-east-1"), truth[1]]),
        "duplicate": grade(truth, truth + truth[:1]),
        "exact": grade(truth, truth[::-1]),
    }
    (HERE / "controls.json").write_text(json.dumps(checks, indent=2) + "\n")
    if checks != json.loads((HERE / "proposals.json").read_text())[0]["expected"]:
        raise ValueError("grader calibration failed")


def dataset(size, trial):
    names = (f"9800000000{trial}1", f"9800000000{trial}2")
    scopes = {name: {"Buckets": []} for name in names}
    expected = []
    for i in range(size):
        account = names[(i + trial) % 2]
        name = f"replay-{size}-{trial}-{i:05}"
        region = ("us-west-2", "us-east-1", "eu-west-1")[i % 3]
        expected.append((account, name, region))
        scopes[account]["Buckets"].append(
            dict(Name=name, Region=region, CreationDate="2025-01-01")
        )
    return scopes, expected


def setup(root, scopes):
    for pkg in ("cloud-inventory", "cloud-aws"):
        shutil.copytree(
            HERE.parents[1] / "integrations" / "cloud" / "packages" / pkg, root / pkg
        )
    (root / "seikika.yaml").write_text("""apiVersion: seikika.com/v1alpha1
portal: {name: replay, owner: group:platform, seikika: "0.1"}
include:
  - {package: cloud-inventory}
  - {package: cloud-aws, with: {runtime: cloud-inventory/collect.py}}
""")
    (root / "fixtures").mkdir()
    config = {k: {"minimum": {"Buckets": len(v["Buckets"])}} for k, v in scopes.items()}
    (root / "aws-plan.json").write_text(json.dumps(dict(provider="aws", scopes=config)))
    (root / "aws.json").write_text(
        json.dumps(dict(provider="aws", scopes=scopes, observed=time.time()))
    )


def seikika(root, provider="aws"):
    with (root / f"fixtures/cloud-{provider}.ndjson").open("w") as stream:
        subprocess.run(
            [
                sys.executable,
                "-B",
                "cloud-inventory/collect.py",
                f"cloud-{provider}/collect.py",
                f"{provider}-plan.json",
                f"{provider}.json",
            ],
            cwd=root,
            stdout=stream,
            check=True,
        )
    subprocess.run(
        ["seikika", "derive", ".", "--out", "derived"],
        cwd=root,
        check=True,
        stdout=subprocess.DEVNULL,
    )
    entities = json.loads((root / "derived/expected/entities.json").read_text())
    rows = []
    for entity in entities:
        if entity["kind"] == "CloudResource":
            f = entity["fields"]
            (account,) = f["membership"]
            rows.append((account, f["nativeId"], f["region"]))
    return rows


def cartography(session, load, scopes):
    for account, data in scopes.items():
        load(session, data, account, 123456)
    return [
        tuple(row)
        for row in session.run(
            "MATCH (b:AWSS3Bucket) OPTIONAL MATCH (a:AWSAccount)-[:RESOURCE]->(b) RETURN a.id,b.name,b.region"
        )
    ]


def digest(rows):
    return hashlib.sha256(
        json.dumps(sorted(rows), separators=(",", ":")).encode()
    ).hexdigest()


def trials(session, load, receipts):
    for label in ("AWSAccount", "AWSS3Bucket"):
        session.run(
            f"CREATE CONSTRAINT IF NOT EXISTS FOR (n:{label}) REQUIRE n.id IS UNIQUE"
        ).consume()
    for size in (10, 100, 1000):
        for trial in range(3):
            scopes, expected = dataset(size, trial)
            if session.run("MATCH (n) RETURN count(n)").single()[0]:
                raise RuntimeError("requires an empty disposable database")
            session.run(
                "UNWIND $accounts AS id CREATE (:AWSAccount {id:id})",
                accounts=list(scopes),
            ).consume()
            with tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                setup(root, scopes)
                arms = ["seikika", "cartography"]
                if len(receipts) % 4:
                    arms.reverse()
                for arm in arms:
                    start = time.perf_counter()
                    rows = (
                        seikika(root)
                        if arm == "seikika"
                        else cartography(session, load, scopes)
                    )
                    elapsed = time.perf_counter() - start
                    result = dict(
                        arm=arm,
                        size=size,
                        trial=trial + 1,
                        seconds=round(elapsed, 6),
                        rows=len(rows),
                        expected=digest(expected),
                        actual=digest(rows),
                        exact=grade(expected, rows),
                    )
                    receipts.append(result)
                    if not result["exact"]:
                        result["missing"] = list(
                            (Counter(expected) - Counter(rows)).elements()
                        )[:10]
                        result["extra"] = list(
                            (Counter(rows) - Counter(expected)).elements()
                        )[:10]
                        raise ValueError(result)
            session.run(
                "MATCH (b:AWSS3Bucket) WHERE b.id IN $ids DETACH DELETE b",
                ids=[r[1] for r in expected],
            ).consume()
            session.run(
                "MATCH (a:AWSAccount) WHERE a.id IN $ids DELETE a", ids=list(scopes)
            ).consume()


def main():
    controls()
    if sys.argv[1:] == ["controls"]:
        return
    from cartography.intel.aws.s3 import load_s3_buckets
    from neo4j import GraphDatabase

    version = metadata.version("cartography")
    if version != "0.145.0":
        raise ValueError("use cartography==0.145.0")
    receipts = []
    result = dict(
        cartography=version,
        python=sys.version.split()[0],
        seikika=subprocess.check_output(["seikika", "--version"], text=True).strip(),
        trials=receipts,
        exact=False,
    )
    try:
        with (
            GraphDatabase.driver(
                "bolt://127.0.0.1:17687", auth=("neo4j", os.environ["REPLAY_PASSWORD"])
            ) as driver,
            driver.session() as session,
        ):
            result["neo4j"] = session.run(
                "CALL dbms.components() YIELD versions RETURN versions[0]"
            ).single()[0]
            if result["neo4j"] != "5.26.0":
                raise ValueError("use Neo4j 5.26.0")
            trials(session, load_s3_buckets, receipts)
            result["exact"] = len(receipts) == 18 and all(r["exact"] for r in receipts)
            if not result["exact"]:
                raise ValueError("incomplete comparison")
    finally:
        (HERE / "results.json").write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    main()
