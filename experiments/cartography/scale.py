"""Open fan-out replay. Only use a private, empty, disposable Neo4j."""

from contextlib import ExitStack
from copy import deepcopy
from importlib import metadata
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

import yaml
from fixtures import ROOT, cluster, setup
from run import HERE, digest, grade

SDK = ROOT / "extensions/connectors/python"
ENGINE = ROOT / "target/release/examples/inventory"


def dataset(n):
    raw = cluster(n)
    for kind, start, step, count in (
        ("Pod", 0, 3, 8),
        ("Service", 0, 1, 3),
        ("RoleBinding", 0, 1, 3),
    ):
        for row in raw[kind][start::step]:
            for i in range(1, count):
                extra = deepcopy(row)
                for key in ("uid", "name"):
                    extra["metadata"][key] += str(i)
                raw[kind].append(extra)
    return raw


def expected(n, tick):
    return [
        tuple(f"shop-{i}/{name}" for name in (svc, pod, "worker", grant, "config"))
        for i in range(0, n, 2)
        if i or tick % 2 == 0
        for svc in ("gateway", "gateway1", "gateway2")
        for pod in ("api", *(f"api{k}" for k in range(1, 8)))
        for grant in ("grant", "grant1", "grant2")
    ]


def controls():
    truth = expected(4, 1)
    wrong = [(*truth[0][:2], "shop-0/worker", *truth[0][3:]), *truth[1:]]
    receipt = dict(
        wrongAccount=grade(truth, wrong),
        duplicate=grade(truth, [truth[1], *truth[1:]]),
        exact=grade(truth, truth[::-1]),
    )
    (HERE / "scale-controls.json").write_text(json.dumps(receipt, indent=2) + "\n")
    proposal = next(
        p
        for p in json.loads((HERE / "proposals.json").read_text())
        if p["id"] == "cartography-scale"
    )
    if receipt != proposal["expected"]:
        raise RuntimeError(receipt)


def send(proc, data):
    proc.stdin.write(json.dumps(data) + "\n")
    proc.stdin.flush()


def start(stack, root):
    doc = yaml.safe_load((root / "seikika.yaml").read_text())
    doc.pop("include")
    for name in (
        "cloud-inventory/fragments/inventory",
        "cloud-kubernetes/fragments/connector",
    ):
        fragment = yaml.safe_load((root / (name + ".yaml")).read_text())
        for key, value in fragment.items():
            doc.setdefault(key, []).extend(value)
    conn = doc["connectors"][0]
    conn.pop("config")
    conn["package"] = "builtin:fixture"
    config = dict(
        adapter="cloud-kubernetes/collect.py",
        plan="kubernetes-plan.json",
        snapshot="kubernetes.json",
        records=conn["records"],
    )

    def launch(*args):
        p = stack.enter_context(
            subprocess.Popen(
                args,
                cwd=root,
                text=True,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                env=dict(
                    os.environ,
                    PYTHONPATH=str(SDK),
                    SEIKIKA_CONNECTOR_CONFIG=json.dumps(config),
                ),
            )
        )
        stack.callback(p.stdin.close)
        return p

    source = launch(sys.executable, "-B", "cloud-inventory/stdio.py")
    registered = json.loads(source.stdout.readline())
    if registered["capabilities"]["resync"] != sorted(conn["records"]):
        raise ValueError(registered)
    send(source, dict(type="welcome", protocol="v1", features=[]))
    engine = launch(ENGINE)
    send(engine, doc)
    if engine.stdout.readline().strip() != "ready":
        raise RuntimeError("engine failed")
    return source, engine, conn["records"]


def resync(source, kinds, tick):
    cid = f"cmd_{tick}"
    send(source, dict(type="command", command="resync", command_id=cid, kinds=kinds))
    records = []
    completed = []
    for line in source.stdout:
        frame = json.loads(line)
        if frame["command_id"] != cid:
            raise ValueError("wrong response")
        if frame["type"] == "record":
            records.append(
                dict(
                    connector="cloud-kubernetes",
                    kind=frame["kind"],
                    external_id=frame["externalId"],
                    data=frame["data"],
                )
            )
        if frame["type"] == "snapshot_complete":
            completed.append(frame["kind"])
        if frame["type"] == "complete":
            if (
                frame["status"] != "succeeded"
                or completed != kinds
                or frame["counts"]["records"] != len(records)
            ):
                raise ValueError(frame)
            return records
    raise EOFError


def evaluate(source, engine, kinds, tick, trial):
    start_time = time.perf_counter()
    records = resync(source, kinds, tick)
    trial["resync"] = time.perf_counter() - start_time
    send(engine, records)
    result = json.loads(engine.stdout.readline())
    scores = result.pop("scores")
    trial.update(result)
    if len(scores) != 10 * trial["namespaces"]:
        raise ValueError("missing pod decisions")
    rows = []
    for pod, score in scores.items():
        status = score["rules"]["review-access"]
        if status == "pass":
            continue
        if status != "fail":
            raise ValueError(status)
        for services, target, account, grant, _ in score["evidence"]["review-access"]:
            if target != pod:
                raise ValueError(target)
            binding, role = grant.split(" -> ")
            for svc in services:
                rows.append(
                    tuple(
                        v.removeprefix(prefix + ":demo/")
                        for prefix, v in zip(
                            ("service", "pod", "account", "binding", "role"),
                            (svc, pod, account, binding, role),
                        )
                    )
                )
    return rows


def compare(session, n, trials):
    from workloads import cartography

    if session.run("MATCH (n) RETURN count(n)").single()[0]:
        raise RuntimeError("requires an empty disposable Neo4j")
    session.run("CREATE (:KubernetesCluster {name:'demo',id:'demo'})").consume()
    raw = dataset(n)
    with tempfile.TemporaryDirectory() as tmp, ExitStack() as stack:
        root = Path(tmp)
        setup(root, {"kubernetes": ("demo", raw, {})})
        workers = start(stack, root)
        for tick in range(5):
            raw["Role"][0]["rules"][0]["verbs"] = ["update" if tick % 2 else "get"]
            (root / "kubernetes.json").write_text(
                json.dumps(
                    dict(
                        provider="kubernetes",
                        observed=time.time(),
                        scopes={"demo": raw},
                    )
                )
            )
            truth = expected(n, tick)
            trial = dict(
                namespaces=n, tick=tick, paths=len(truth), expected=digest(truth)
            )
            trials.append(trial)
            for arm in ("rust", "cartography") if tick % 2 else ("cartography", "rust"):
                start_time = time.perf_counter()
                rows = (
                    cartography(session, raw)
                    if arm == "cartography"
                    else evaluate(*workers, tick, trial)
                )
                trial[arm + "Pipeline"] = time.perf_counter() - start_time
                trial[arm + "Digest"] = digest(rows)
                if not grade(truth, rows):
                    raise ValueError((arm, len(rows), len(truth)))
            trial["exact"] = True
    session.run("""MATCH (n) WHERE n.id STARTS WITH 'demo/' OR n.id STARTS WITH 'shop-'
                    OR (n:KubernetesCluster AND n.id='demo') DETACH DELETE n""").consume()


def main():
    from neo4j import GraphDatabase

    version = metadata.version("cartography")
    evidence = dict(
        cartography=version,
        python=sys.version.split()[0],
        neo4j="5.26.0",
        rust=subprocess.check_output(["rustc", "--version"], text=True).strip(),
        trials=[],
    )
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
            raise ValueError("check versions")
        try:
            for n in (32, 256):
                compare(session, n, evidence["trials"])
        finally:
            (HERE / "scale-results.json").write_text(
                json.dumps(evidence, indent=2) + "\n"
            )


if __name__ == "__main__":
    controls()
    if "--controls" not in sys.argv:
        main()
