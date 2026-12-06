"""Replay a merged fixture onto a fresh target and challenge its destructive-change gate."""

import argparse
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import tempfile

import boto3
import requests

from forge import GitLab
from lab import execute, port, service, wait_ready


def promote_plan(work, env, policy, plan):
    """Apply the exact saved plan only on an explicit OPA allow decision."""
    path = work / plan
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    payload = execute("terraform", "show", "-json", plan, cwd=work, env=env)
    evaluation = json.loads(
        execute(
            "opa",
            "eval",
            "--fail",
            "--stdin-input",
            "--format=json",
            "--data",
            str(policy),
            "--data",
            "protected.json",
            "data.infrastructure.change",
            cwd=work,
            input=payload,
        )
    )
    decision = evaluation["result"][0]["expressions"][0]["value"]
    allowed, findings = decision["allow"], decision["findings"]
    if (
        type(allowed) is not bool
        or not isinstance(findings, list)
        or (allowed and findings)
    ):
        raise ValueError("Invalid destructive-change decision")
    if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
        raise ValueError("Saved Terraform plan changed during review")
    applied = False
    if allowed:
        execute("terraform", "apply", "-input=false", plan, cwd=work, env=env)
        applied = True
    return dict(planSHA256=digest, allowed=allowed, findings=findings, applied=applied)


def promotion(forge, output):
    jobs = {j["id"]: j for j in json.loads((output / "jobs.json").read_text())}
    release = jobs["studio-archive"]["project"]
    denied = jobs["studio-logs"]["project"]

    def files(project):
        return forge.request(
            "GET",
            project + "/repository/tree",
            params={"ref": "release", "recursive": True},
        ).json()

    assert not any(f["path"].startswith("infra/") for f in files(denied))
    assert "infra/main.tf" in {f["path"] for f in files(release)}
    branch = forge.request("GET", release + "/repository/branches/release").json()
    release_revision = branch["commit"]["id"]
    mr = forge.request(
        "GET", f"{release}/merge_requests/{jobs['studio-archive']['mr']}"
    ).json()
    assert mr["state"] == "merged" and mr["sha"] == jobs["studio-archive"]["sha"]
    assert release_revision in (
        mr.get("merge_commit_sha"),
        mr.get("squash_commit_sha"),
        mr["sha"],
    )
    policy = (
        Path(__file__).resolve().parents[3]
        / "packages/infrastructure/examples/destructive-change/protect.rego"
    )
    with tempfile.TemporaryDirectory() as tmp, ExitStack() as resources:
        work = Path(tmp)
        forge.checkout(release, release_revision, [Path("main.tf")], work)
        endpoint = "http://127.0.0.1:" + str(port())
        service(
            resources,
            work,
            "moto",
            "moto_server",
            "-H",
            "127.0.0.1",
            "-p",
            endpoint.split(":")[-1],
        )
        wait_ready(lambda: requests.get(endpoint, timeout=1).ok, "promotion target")
        env = dict(os.environ, AWS_EC2_METADATA_DISABLED="true", CHECKPOINT_DISABLE="1")
        address = "aws_s3_bucket.archive"
        scope = work / "protected.json"
        execute("terraform", "init", "-input=false", cwd=work, env=env)
        execute(
            "terraform",
            "plan",
            "-input=false",
            "-out=create.plan",
            "-var=endpoint=" + endpoint,
            cwd=work,
            env=env,
        )
        client = boto3.client(
            "s3",
            endpoint_url=endpoint,
            region_name="us-east-1",
            aws_access_key_id="testing",
            aws_secret_access_key="testing",
        )
        # A missing scope challenges the same plan that subsequently creates the bucket.
        scope.write_text("{}")
        missing_scope = promote_plan(work, env, policy, "create.plan")
        assert not missing_scope["allowed"] and not missing_scope["applied"]
        assert not client.list_buckets()["Buckets"]
        scope.write_text(json.dumps({"protected_addresses": [address]}))
        create = promote_plan(work, env, policy, "create.plan")
        assert create["planSHA256"] == missing_scope["planSHA256"]
        assert create["applied"] and not create["findings"]
        assert (
            client.get_bucket_versioning(Bucket="studio-archive")["Status"] == "Enabled"
        )
        execute(
            "terraform",
            "plan",
            "-destroy",
            "-input=false",
            "-out=delete.plan",
            "-var=endpoint=" + endpoint,
            cwd=work,
            env=env,
        )
        destroy = promote_plan(work, env, policy, "delete.plan")
        assert not destroy["applied"] and destroy["findings"] == [
            address + ": protected resource scheduled for deletion"
        ]
        buckets = [b["Name"] for b in client.list_buckets()["Buckets"]]
        assert buckets == ["studio-archive"]
        summary = {
            "mergedReleaseRevision": release_revision,
            "deployedBuckets": buckets,
            "deniedReleaseContainsInfrastructure": False,
            "missingScopeDecision": missing_scope,
            "createDecision": create,
            "destroyDecision": destroy,
            "createPlanFindings": create["findings"],
            "destroyPlanFindings": destroy["findings"],
            "destroyApplied": destroy["applied"],
        }
        (output / "promotion.json").write_text(json.dumps(summary, indent=2) + "\n")
        print(json.dumps(summary))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gitlab-env", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    promotion(GitLab(args.gitlab_env), args.out)
