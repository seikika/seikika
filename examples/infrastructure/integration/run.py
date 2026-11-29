"""Build private GitLab projects, exercise native IaC tools, serve portals and check CI decisions."""

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile
from uuid import uuid4

import requests

from forge import GitLab
from lab import execute, local_cloud, port, wait_ready
from probes import probe, result
from contextlib import ExitStack

HERE = Path(__file__).resolve().parent
EXAMPLE = HERE.parent
PACKAGE = EXAMPLE.parents[1] / "packages/infrastructure"
# Independent expectations for the seeded defects. Unlisted rules should pass.
DEFECTS = {
    "studio-logs": {"release": "fail", "policy": "fail", "recovery": "fail"},
    "regional-ledger": {"drift": "fail"},
    "regional-host": {"drift": "fail"},
    "global-overlay": {"release": "fail", "policy": "fail"},
    "global-blob": {
        "change-evidence": "fail",
        "preview": "unknown",
        "recovery": "unknown",
    },
    "global-composition": {"drift": "unknown"},
    # Moto's CloudFormation path ignores the synthesized VersioningConfiguration.
    "global-backup": {"drift": "fail", "recovery": "fail"},
}


def write(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n")


def install_portal(path):
    portal = path / ".seikika"
    shutil.copytree(
        PACKAGE,
        portal / "package",
        dirs_exist_ok=True,
        ignore=shutil.ignore_patterns("tests", "__pycache__"),
    )
    shutil.copyfile(PACKAGE / "examples/portal.yaml", portal / "seikika.yaml")
    return portal


def check_report(report, rows):
    scores = report["scores"]
    for stack in rows:
        name = stack["id"]
        expected = DEFECTS.get(name, {})
        entry = scores["infrastructure"]["stack:" + name]
        for rule in (
            "accountability",
            "release-evidence",
            "change-evidence",
            "preview",
            "release",
            "policy",
            "drift",
        ):
            assert entry["rules"][rule] == expected.get(rule, "pass"), (
                name,
                rule,
                entry,
            )
        if name == "global-blob":
            assert entry["level"] == "bronze", entry
        restore = scores["infrastructure-recovery"]["stack:" + name]
        if stack["durable"]:
            assert restore["rules"]["recovery"] == expected.get("recovery", "pass"), (
                name,
                restore,
            )
        else:
            assert restore["level"] == "skipped", (name, restore)


def portal_run(directory, inventory, receipts):
    directory.mkdir(exist_ok=True)
    portal = install_portal(directory)
    manifest = portal / "seikika.yaml"
    manifest.write_text(
        manifest.read_text().replace(
            "title: Infrastructure quality",
            f"title: Infrastructure quality · {directory.name}",
        )
    )
    write(directory / "inventory.json", inventory)
    write(directory / "receipts.json", receipts)
    execute("seikika", "validate", ".seikika", cwd=directory)
    execute(
        "seikika", "report", ".seikika", "-o", "web", "--out", "public", cwd=directory
    )
    report = json.loads((directory / "public/report.json").read_text())
    check_report(report, inventory)
    with ExitStack() as processes:
        listener = "127.0.0.1:" + str(port())
        # The live runner resolves its configured working directory from the server's cwd.
        import subprocess

        with (directory / "server.log").open("w") as log:
            server = subprocess.Popen(
                ["seikika", "serve", ".seikika", "--listen", listener],
                cwd=directory,
                stdout=log,
                stderr=subprocess.STDOUT,
                env=dict(os.environ, SEIKIKA_STATE_DIR=str(directory / "state")),
            )

            def stop():
                server.terminate()
                server.wait(timeout=15)

            processes.callback(stop)
            url = "http://" + listener
            wait_ready(lambda: requests.get(url + "/readyz", timeout=1).ok, "Seikika")
            assert requests.get(url + "/", timeout=5).ok
            for row in inventory:
                key = "stack:" + row["id"]

                def read():
                    response = requests.get(
                        url + "/v1/entities/" + key + "/scorecards",
                        headers={"x-seikika-user": "reviewer"},
                        timeout=2,
                    )
                    return response.json() if response.ok else None

                wait_ready(read, "scorecards for " + key)
                live = read()["scorecards"]
                for card in ("infrastructure", "infrastructure-recovery"):
                    expected = report["scores"][card][key]
                    assert live[card]["level"] == expected["level"], (key, live)
                    actual_rules = live[card].get("rules", {})
                    assert {
                        name: rule["outcome"] for name, rule in actual_rules.items()
                    } == expected.get("rules", {}), (key, live)
                    for name, evidence in expected.get("evidence", {}).items():
                        assert actual_rules[name]["evidence"] == evidence, (
                            key,
                            name,
                            actual_rules[name],
                        )
    return report


def run(args):
    matrix = json.loads((EXAMPLE / "matrix.json").read_text())
    # The lab's resource checks live in these two observer modules. Their content
    # selects the effective profile independently of the candidate repository.
    profiles = {
        name: hashlib.sha256((HERE / name).read_bytes()).hexdigest()
        for name in ("probes.py", "hosts.py")
    }
    policy_revision = (
        "sha256:"
        + hashlib.sha256(json.dumps(profiles, sort_keys=True).encode()).hexdigest()
    )
    forge = GitLab(args.gitlab_env)
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    run_id = "iac-" + uuid4().hex[:10]
    root = forge.group(run_id)
    forge.policy(root, HERE)
    groups = {
        name: forge.group(name, root) for name in sorted({s["org"] for s in matrix})
    }
    inventories, receipts, jobs = [], [], []
    with tempfile.TemporaryDirectory() as tmp:
        scratch = Path(tmp)
        with local_cloud(scratch) as (env, aws, az):
            crd = args.crossplane_crd.read_bytes()
            assert (
                hashlib.sha256(crd).hexdigest()
                == "bf05e4ba6b676d95ade3b122ed9d2004f3d681b62b306874ad743cdc0fac0d6f"
            )
            execute(
                "kubectl", "apply", "-f", str(args.crossplane_crd.resolve()), env=env
            )

            def exercise(stack):
                name = stack["id"]
                print("Exercising", name, flush=True)
                api, sha, mr, protected, files = forge.project(
                    stack, groups[stack["org"]], EXAMPLE / "stacks" / name
                )
                checkout = scratch / name
                forge.checkout(api, sha, files, checkout)
                checks = probe(stack, checkout, env, aws, az)
                checks["release"] = result(
                    protected,
                    f"{api}/protected_branches/release: direct pushes {'disabled' if protected else 'allowed'}",
                )
                inventory = dict(
                    stack,
                    policyRevision=policy_revision,
                    title=f"{name} ({stack['framework']})",
                    environment="lab",
                    revision=sha,
                    links=[{"title": "GitLab merge request", "url": mr["web_url"]}],
                    description=f"{stack['target']} in the integration lab. GitLab records the merge decision on the linked request.",
                )
                detail = {
                    "global-blob": "ARM what-if and version recovery unavailable in the Azure data-plane lab",
                    "global-composition": "Definition admitted. No external Crossplane provider observed.",
                }.get(name, "Framework preview and target observations")
                receipt = dict(
                    id=name,
                    target=stack["target"],
                    owner=stack["owner"],
                    durable=stack["durable"],
                    framework=stack["framework"],
                    policyRevision=policy_revision,
                    environment="lab",
                    revision=sha,
                    observedAt=datetime.now(timezone.utc).isoformat(),
                    detail=detail,
                    controls=checks,
                )
                pipeline = forge.submit(api, inventory, receipt)
                return (
                    inventory,
                    receipt,
                    dict(
                        id=name, project=api, pipeline=pipeline, mr=mr["iid"], sha=sha
                    ),
                )

            with ThreadPoolExecutor(max_workers=3) as pool:
                futures = {
                    pool.submit(exercise, stack): stack["id"] for stack in matrix
                }
                failures = {}
                for future in as_completed(futures):
                    name = futures[future]
                    try:
                        inventory, receipt, job = future.result()
                    except Exception as err:
                        failures[name] = str(err)
                        print(f"{name} integration error: {err}", flush=True)
                        continue
                    inventories.append(inventory)
                    receipts.append(receipt)
                    jobs.append(job)
                    write(output / "jobs.json", jobs)
                    write(output / "inventory.json", inventories)
                    write(output / "receipts.json", receipts)
                if failures:
                    raise RuntimeError(
                        f"Fixture execution failed for {', '.join(failures)}"
                    )
    verify(forge, output)


def verify(forge, output):
    inventory = json.loads((output / "inventory.json").read_text())
    receipts = json.loads((output / "receipts.json").read_text())
    jobs = json.loads((output / "jobs.json").read_text())
    assert {j["id"] for j in jobs} == {
        s["id"] for s in json.loads((EXAMPLE / "matrix.json").read_text())
    }
    history_path = output / "results.json"
    history = (
        {r["id"]: r for r in json.loads(history_path.read_text())}
        if history_path.exists()
        else {}
    )
    results = []
    for row, receipt, job in zip(inventory, receipts, jobs, strict=True):
        name = row["id"]
        assert name == receipt["id"] == job["id"]
        dest = output / name
        dest.mkdir(exist_ok=True)
        ci, ci_report = forge.verdict(
            job["project"],
            job["pipeline"],
            "failed" if name in DEFECTS else "success",
            dest,
            job["mr"],
        )
        previous = history.get(name, {})
        if (
            ci["merge"] == "merged"
            and previous.get("sha") == row["revision"]
            and previous.get("pipeline") == ci["pipeline"]
        ):
            ci["mergeHTTP"] = previous["mergeHTTP"]
        row["description"] = (
            f"{row['target']} · Recorded GitLab decision for {row['revision'][:12]}: "
            f"job {ci['job']} {ci['status']}, merge {'accepted' if ci['status'] == 'success' else 'refused'}. "
            f"Job finished {ci['finishedAt']}."
        )
        row["links"].append({"title": f"GitLab job {ci['job']}", "url": ci["jobUrl"]})
        report = portal_run(dest, [row], [receipt])
        check_report(ci_report, [row])
        assert report["scores"] == ci_report["scores"]
        results.append(
            dict(
                id=name,
                sha=row["revision"],
                project=job["project"],
                mr=job["mr"],
                levels={
                    k: v["stack:" + name]["level"] for k, v in report["scores"].items()
                },
                **ci,
            )
        )
        print(name, ci, flush=True)
    write(output / "results.json", results)
    for org in ("studio", "regional", "global", "fleet"):
        indices = [
            i for i, r in enumerate(inventory) if org == "fleet" or r["org"] == org
        ]
        portal_run(
            output / org,
            [inventory[i] for i in indices],
            [receipts[i] for i in indices],
        )
    print(
        f"{len(jobs)} project portals, three organization portals and one combined portal verified."
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--gitlab-env", required=True, type=Path)
    p.add_argument("--crossplane-crd", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument(
        "--verify-existing",
        action="store_true",
        help="Verify retained observations and GitLab pipelines",
    )
    args = p.parse_args()
    if args.verify_existing:
        verify(GitLab(args.gitlab_env), args.out.resolve())
    else:
        run(args)
