"""Additional storage loader comparisons using the S3 tuple grader and controls."""

import json
import os
import sys
import subprocess
import tempfile
import time
from importlib import metadata
from pathlib import Path

from cartography.intel.azure import storage as azure
from cartography.intel.gcp import storage as gcp
from neo4j import GraphDatabase

from fixtures import setup
from run import HERE, controls, digest, grade, seikika


def dataset(provider, n, trial):
    scope = (
        str(100000000000 + trial)
        if provider == "gcp"
        else f"00000000-0000-0000-0000-{trial:012}"
    )
    raw = []
    truth = []
    for i in range(n):
        name = f"teststorage{trial}n{i}"
        if provider == "gcp":
            location = ("US", "EU")[i % 2]
            native = name
            raw.append(dict(id=name, name=name, location=location, projectNumber=scope))
        else:
            location = ("eastus", "westus")[i % 2]
            native = f"/subscriptions/{scope}/resourceGroups/test/providers/Microsoft.Storage/storageAccounts/{name}"
            raw.append(
                dict(
                    id=native,
                    name=name,
                    location=location,
                    type="Microsoft.Storage/storageAccounts",
                )
            )
        truth.append((scope, native.lower(), location))
    return scope, raw, truth


def ingest(session, provider, scope, raw):
    if provider == "gcp":
        gcp.load_gcp_buckets(
            session, gcp.transform_gcp_buckets({"items": raw}), scope, 123456
        )
        query = "MATCH (b:GCPBucket) OPTIONAL MATCH (a:GCPProject)-[:RESOURCE]->(b) RETURN a.id,b.id,b.location"
    else:
        azure.load_storage_account_data(
            session, scope, [azure.transform_storage_account(x) for x in raw], 123456
        )
        query = "MATCH (b:AzureStorageAccount) OPTIONAL MATCH (a:AzureSubscription)-[:RESOURCE]->(b) RETURN a.id,toLower(b.id),b.location"
    return [tuple(row) for row in session.run(query)]


def trial(session, provider, n, index, results):
    scope, raw, truth = dataset(provider, n, index)
    parent, label, kind = (
        ("GCPProject", "GCPBucket", "buckets")
        if provider == "gcp"
        else ("AzureSubscription", "AzureStorageAccount", "accounts")
    )
    if session.run("MATCH (n) RETURN count(n)").single()[0]:
        raise RuntimeError("disposable database must be empty")
    session.run(f"CREATE (a:{parent} {{id:$scope}})", scope=scope).consume()
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        setup(root, {provider: (scope, {kind: raw}, {})})
        (root / "fixtures").mkdir()
        order = ["cartography", "seikika"]
        if len(results) % 4:
            order.reverse()
        for arm in order:
            start = time.perf_counter()
            rows = (
                seikika(root, provider)
                if arm == "seikika"
                else ingest(session, provider, scope, raw)
            )
            results.append(
                dict(
                    provider=provider,
                    size=n,
                    trial=index + 1,
                    arm=arm,
                    seconds=round(time.perf_counter() - start, 6),
                    rows=len(rows),
                    expected=digest(truth),
                    actual=digest(rows),
                    exact=grade(truth, rows),
                )
            )
            if not results[-1]["exact"]:
                raise ValueError((truth[:3], rows[:3]))
    session.run(
        f"MATCH (b:{label}) WHERE b.id IN $ids DETACH DELETE b",
        ids=[r["id"] for r in raw],
    ).consume()
    session.run(f"MATCH (a:{parent} {{id:$scope}}) DELETE a", scope=scope).consume()


def main():
    controls()
    result = {
        "cartography": metadata.version("cartography"),
        "python": sys.version.split()[0],
        "seikika": subprocess.check_output(["seikika", "--version"], text=True).strip(),
        "trials": [],
        "exact": False,
    }
    with (
        GraphDatabase.driver(
            "bolt://127.0.0.1:17687", auth=("neo4j", os.environ["REPLAY_PASSWORD"])
        ) as db,
        db.session() as session,
    ):
        result["neo4j"] = session.run(
            "CALL dbms.components() YIELD versions RETURN versions[0]"
        ).single()[0]
        if result["cartography"] != "0.145.0" or result["neo4j"] != "5.26.0":
            raise ValueError("check pinned versions")
        try:
            for provider in ("azure", "gcp"):
                for n in (10, 100):
                    for i in range(3):
                        trial(session, provider, n, i, result["trials"])
            result["exact"] = len(result["trials"]) == 24 and all(
                t["exact"] for t in result["trials"]
            )
        finally:
            (HERE / "storage.json").write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    main()
