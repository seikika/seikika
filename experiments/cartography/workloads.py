"""Load the same Kubernetes objects into both pipelines and compare complete paths."""

import json
import os
import sys
import subprocess
import tempfile
import time
from importlib import metadata
from pathlib import Path

from cartography.intel.kubernetes import pods, rbac, services
from kubernetes.client import ApiClient
from neo4j import GraphDatabase
from fixtures import inputs, setup
from run import HERE, digest, grade

QUERY = """
MATCH (s:KubernetesService)-[:TARGETS]-(p:KubernetesPod)-[:USES_SERVICE_ACCOUNT]-(a:KubernetesServiceAccount)
MATCH (a)-[:SUBJECT]-(b:KubernetesRoleBinding)-[:ROLE_REF]-(r:KubernetesRole)
WHERE s.type='LoadBalancer'
RETURN s.namespace+'/'+s.name,p.namespace+'/'+p.name,a.namespace+'/'+a.name,
       b.namespace+'/'+b.name,r.namespace+'/'+r.name,r.rules
"""


def cartography(session, raw):
    with ApiClient() as client:

        def objects(kind):
            return [
                client.deserialize(json.dumps(obj), "V1" + kind, "application/json")
                for obj in raw[kind]
            ]

        args = (1, "demo", "demo")
        for kind, transform, load in [
            (
                "ServiceAccount",
                rbac.transform_service_accounts,
                rbac.load_service_accounts,
            ),
            ("Role", rbac.transform_roles, rbac.load_roles),
            ("RoleBinding", rbac.transform_role_bindings, rbac.load_role_bindings),
        ]:
            load(session, transform(objects(kind), "demo"), *args)
        data = pods.transform_pods(objects("Pod"), "demo")
        pods.load_pods(session, data, *args)
        services.load_services(
            session, services.transform_services(objects("Service"), data), *args
        )
    result = []
    for row in map(tuple, session.run(QUERY)):
        if any(
            {"", "*"}.intersection(rule["apiGroups"])
            and {"get", "*"}.intersection(rule["verbs"])
            and {"configmaps", "*"}.intersection(rule["resources"])
            for rule in json.loads(row[-1])
        ):
            result.append(tuple(row[:-1]))
    return result


def seikika(root, n):
    report = json.loads(
        subprocess.check_output(["seikika", "report", ".", "-o", "json"], cwd=root)
    )
    workload = report["scores"]["workload"]
    if len(workload) != 3 * n:
        raise ValueError("incomplete pod inventory")
    rows = []
    for pod, row in workload.items():
        status = row["rules"]["review-access"]
        if status == "pass":
            continue
        if status != "fail":
            raise ValueError(status)
        for load_balancers, target, acct, grant, _ in row["evidence"]["review-access"]:
            if target != pod:
                raise ValueError(target)
            binding, role = grant.split(" -> ")
            for service in load_balancers:
                rows.append(
                    tuple(
                        x.split("/", 1)[1] for x in (service, pod, acct, binding, role)
                    )
                )
    return rows


def trial(session, n, order, results):
    dataset = {"kubernetes": inputs(n)["kubernetes"]}
    expected = [
        tuple(
            f"shop-{i}/{name}"
            for name in ("gateway", "api", "worker", "grant", "config")
        )
        for i in range(0, n, 2)
    ]
    if session.run("MATCH (n) RETURN count(n)").single()[0]:
        raise RuntimeError("disposable Neo4j must be empty")
    session.run("CREATE (:KubernetesCluster {name:'demo',id:'demo'})").consume()
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        setup(root, dataset)
        for arm in order:
            start = time.perf_counter()
            rows = (
                seikika(root, n)
                if arm == "seikika"
                else cartography(session, dataset["kubernetes"][1])
            )
            results.append(
                dict(
                    arm=arm,
                    trial=(len(results) // 2) % 3 + 1,
                    namespaces=n,
                    seconds=round(time.perf_counter() - start, 6),
                    expected=digest(expected),
                    actual=digest(rows),
                    rows=len(rows),
                    exact=grade(expected, rows),
                )
            )
            if not results[-1]["exact"]:
                raise ValueError((expected[:3], rows[:3]))
    session.run("""MATCH (n) WHERE n.id STARTS WITH 'demo/' OR n.id STARTS WITH 'shop-'
                    OR (n:KubernetesCluster AND n.id='demo') DETACH DELETE n""").consume()


def controls():
    a = ("n/a", "n/b", "n/c", "n/d", "n/e")
    b = tuple(v.replace("n/", "m/") for v in a)
    truth = [a, b]
    checks = dict(
        exact=grade(truth, [b, a]),
        duplicate=grade(truth, [a, a]),
        wrongAccount=grade(truth, [a[:2] + (b[2],) + a[3:], b]),
    )
    (HERE / "kube-controls.json").write_text(json.dumps(checks, indent=2) + "\n")
    if checks != json.loads((HERE / "proposals.json").read_text())[1]["expected"]:
        raise ValueError("grader calibration failed")


def main():
    controls()
    if sys.argv[1:] == ["controls"]:
        return
    version = metadata.version("cartography")
    result = {
        "cartography": version,
        "python": sys.version.split()[0],
        "neo4j": "5.26.0",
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
        if (
            version != "0.145.0"
            or session.run(
                "CALL dbms.components() YIELD versions RETURN versions[0]"
            ).single()[0]
            != "5.26.0"
        ):
            raise ValueError("check pinned versions")
        try:
            for n in (2, 20):
                for _ in range(3):
                    arms = ["seikika", "cartography"]
                    if len(result["trials"]) % 4:
                        arms.reverse()
                    trial(session, n, arms, result["trials"])
            result["exact"] = len(result["trials"]) == 12 and all(
                t["exact"] for t in result["trials"]
            )
        finally:
            (HERE / "cluster.json").write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    main()
