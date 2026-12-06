"""Native previews and bounded runtime observations against disposable lab endpoints."""

import json
import os
import sys

import boto3
from azure.storage.blob import BlobServiceClient
from botocore.exceptions import ClientError
import yaml

from lab import execute
from hosts import MANAGERS, managed_host


def result(passed, detail):
    return {"passed": passed, "detail": detail}


def kubernetes(stack, source, env):
    framework, name = stack["framework"], stack["id"]

    def run(*args, input=None):
        return execute(*args, cwd=source, env=env, input=input)

    resource = "configmap"
    if framework == "Pulumi":
        state = source.parent / "pulumi-state"
        state.mkdir(exist_ok=True)
        run("pulumi", "login", state.as_uri())
        run("pulumi", "stack", "init", "lab", "--non-interactive")
        preview = run("pulumi", "preview", "--diff", "--non-interactive")
        assert "create" in preview, preview
        run("pulumi", "up", "--yes", "--skip-preview", "--non-interactive")
        desired = yaml.safe_load((source / "Pulumi.yaml").read_text())["resources"][
            "settings"
        ]["properties"]
        preview_source = "pulumi preview --diff"
    else:
        if framework == "Helm":
            rendered = run("helm", "template", name, ".")
        elif framework == "Kustomize":
            rendered = run("kubectl", "kustomize", ".")
        else:
            rendered = (source / "composition.yaml").read_text()
            resource = "composition"
        desired = yaml.safe_load(rendered)
        projected = json.loads(
            run(
                "kubectl",
                "apply",
                "--dry-run=server",
                "-f",
                "-",
                "-o",
                "json",
                input=rendered,
            )
        )
        assert projected["metadata"]["name"] == name
        run("kubectl", "apply", "-f", "-", input=rendered)
        preview_source = "kubectl apply --dry-run=server (admission)"
    live = json.loads(run("kubectl", "get", resource, name, "-o", "json"))
    owner = desired["metadata"].get("labels", {}).get("owner")
    checks = {
        "preview": result(True, f"{preview_source} accepted {resource}/{name}"),
        "policy": result(
            owner == stack["owner"],
            f"{resource}/{name} label owner={owner!r}, required {stack['owner']}",
        ),
    }
    if framework != "Crossplane":
        checks["drift"] = result(
            desired["data"] == live["data"]
            and owner == live["metadata"].get("labels", {}).get("owner"),
            f"kubectl get configmap/{name}: data and owner compared to rendered configuration",
        )
    return checks


def aws_stack(stack, source, env, endpoint):
    name, framework = stack["id"], stack["framework"]

    def client(service):
        return boto3.client(
            service,
            region_name="us-east-1",
            endpoint_url=endpoint,
            aws_access_key_id="testing",
            aws_secret_access_key="testing",
        )

    s3 = client("s3")
    if framework in {"Terraform", "OpenTofu", "Terragrunt / OpenTofu"}:
        cli = {
            "Terraform": "terraform",
            "OpenTofu": "tofu",
            "Terragrunt / OpenTofu": "terragrunt",
        }[framework]
        env = dict(
            env,
            TG_TF_PATH="tofu",
            TG_NON_INTERACTIVE="true",
            TG_LOG_DISABLE="true",
            IAC_AWS_ENDPOINT=endpoint,
        )

        def run(*cmd):
            return execute(cli, *cmd, cwd=source, env=env)

        run("init", "-input=false")
        run("validate")
        run("plan", "-input=false", "-out=lab.plan", "-var=endpoint=" + endpoint)
        plan = json.loads(run("show", "-json", "lab.plan"))
        changes = plan["resource_changes"]
        bucket = next(
            r["change"]["after"] for r in changes if r["type"] == "aws_s3_bucket"
        )
        assert bucket["bucket"] == name
        owner = (bucket.get("tags") or {}).get("Owner")
        versioned = any(
            r["type"] == "aws_s3_bucket_versioning"
            and r["change"]["after"]["versioning_configuration"][0]["status"]
            == "Enabled"
            for r in changes
        )
        preview = (
            f"{cli} show -json lab.plan: {len(changes)} resource changes for {name}"
        )
        run("apply", "-input=false", "lab.plan")
    else:
        if framework == "AWS CDK":
            assembly = source / "cdk.out"
            execute(
                sys.executable,
                "app.py",
                cwd=source,
                env=dict(env, CDK_OUTDIR=str(assembly)),
            )
            template = json.loads((assembly / f"{name}.template.json").read_text())
        else:
            template = json.loads((source / "template.json").read_text())
        props = next(
            r["Properties"]
            for r in template["Resources"].values()
            if r["Type"] == "AWS::S3::Bucket"
        )
        assert props["BucketName"] == name
        owner = next(
            (t["Value"] for t in props.get("Tags", []) if t["Key"] == "Owner"), None
        )
        versioned = props.get("VersioningConfiguration", {}).get("Status") == "Enabled"
        cfn = client("cloudformation")
        change = cfn.create_change_set(
            StackName=name,
            ChangeSetName="candidate",
            ChangeSetType="CREATE",
            TemplateBody=json.dumps(template),
        )["Id"]
        cfn.get_waiter("change_set_create_complete").wait(
            ChangeSetName=change, WaiterConfig={"Delay": 1, "MaxAttempts": 40}
        )
        proposed = cfn.describe_change_set(ChangeSetName=change)
        assert any(
            row["ResourceChange"]["ResourceType"] == "AWS::S3::Bucket"
            for row in proposed["Changes"]
        )
        preview = f"CloudFormation DescribeChangeSet candidate: {len(proposed['Changes'])} proposed changes"
        cfn.execute_change_set(ChangeSetName=change)
        cfn.get_waiter("stack_create_complete").wait(
            StackName=name, WaiterConfig={"Delay": 1, "MaxAttempts": 40}
        )
    if name == "regional-ledger":
        s3.put_bucket_tagging(
            Bucket=name,
            Tagging={"TagSet": [{"Key": "Owner", "Value": "previous-team"}]},
        )
    try:
        tags = s3.get_bucket_tagging(Bucket=name)["TagSet"]
    except ClientError as exc:
        if exc.response["Error"]["Code"] != "NoSuchTagSet":
            raise
        tags = []
    actual_owner = next((tag["Value"] for tag in tags if tag["Key"] == "Owner"), None)
    status = s3.get_bucket_versioning(Bucket=name).get("Status", "Unversioned")
    key = "seikika-recovery-sample"
    original = os.urandom(32)
    first = s3.put_object(Bucket=name, Key=key, Body=original)
    s3.put_object(Bucket=name, Key=key, Body=b"replacement")
    restored = s3.get_object(
        Bucket=name,
        Key=key,
        **({"VersionId": first["VersionId"]} if first.get("VersionId") else {}),
    )
    recovered = restored["Body"].read() == original
    return {
        "preview": result(True, preview),
        "policy": result(
            owner == stack["owner"],
            f"{name} planned Owner={owner!r}, required {stack['owner']}",
        ),
        "drift": result(
            owner == actual_owner and versioned == (status == "Enabled"),
            f"S3 GetBucketTagging Owner={actual_owner!r} vs desired {owner!r}; GetBucketVersioning={status}",
        ),
        "recovery": result(
            recovered,
            f"S3 {name}/{key}: read after overwrite, original bytes {'recovered' if recovered else 'unavailable'}",
        ),
    }


def host(stack, source, env):
    dest = source.parent / "managed-host"
    dest.mkdir()
    args = [
        "ansible-playbook",
        "-i",
        "localhost,",
        "playbook.yaml",
        "-e",
        f"fixture_root={dest}",
    ]
    preview = execute(*args, "--check", "--diff", cwd=source, env=env)
    assert "routing.conf" in preview and "changed=1" in preview
    execute(*args, cwd=source, env=env)
    path = dest / "routing.conf"
    # Simulate an out-of-band modification of the managed file.
    path.write_text(path.read_text().replace("west", "east"))
    refreshed = execute(*args, "--check", "--diff", cwd=source, env=env)
    return {
        "preview": result(
            True, "ansible-playbook --check --diff showed routing.conf before apply"
        ),
        "policy": result(
            "owner=" + stack["owner"] in preview,
            "Ansible copy diff includes the responsible team",
        ),
        "drift": result(
            "changed=0" in refreshed,
            "Second check-mode diff found the host region had changed from west to east",
        ),
    }


def azure(stack, source, env, connection):
    compiled = json.loads(
        execute(
            "bicep",
            "build",
            "main.bicep",
            "--stdout",
            cwd=source,
            env=dict(env, DOTNET_BUNDLE_EXTRACT_BASE_DIR=str(source.parent / "dotnet")),
        )
    )
    target = next(
        r
        for r in compiled["resources"]
        if r["type"].lower().endswith("blobservices/containers")
    )
    props = target["properties"]
    name = stack["id"]
    assert name in target["name"]
    storage = BlobServiceClient.from_connection_string(
        connection, api_version="2023-11-03"
    )
    bucket = storage.create_container(
        name,
        metadata=props["metadata"],
        public_access=None
        if props["publicAccess"] == "None"
        else props["publicAccess"],
    )
    actual = bucket.get_container_properties()
    return {
        "policy": result(
            props["metadata"].get("owner") == stack["owner"]
            and props["publicAccess"] == "None",
            "Compiled ARM container properties: private access and records owner",
        ),
        "drift": result(
            actual.metadata == props["metadata"] and actual.public_access is None,
            "Azurite Get Container Properties matched compiled metadata and private access",
        ),
    }


def probe(stack, source, env, aws, az):
    if stack["framework"] in MANAGERS:
        return managed_host(stack, source)
    if stack["framework"] == "Ansible":
        return host(stack, source, env)
    if stack["framework"] == "Bicep / ARM":
        return azure(stack, source, env, az)
    if stack["target"].startswith("aws/"):
        return aws_stack(stack, source, env, aws)
    return kubernetes(stack, source, env)
