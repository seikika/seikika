"""Run an isolated AWS inventory lifecycle with Moto. No cloud access."""

from contextlib import contextmanager
import json
import os
from pathlib import Path
import runpy
import tempfile
from unittest.mock import patch

from fixtures import ROOT

REFRESH = runpy.run_path(str(ROOT / "integrations/cloud/refresh.py"))
AWS = REFRESH["adapter"]("aws")
HOST = REFRESH["HOST"]
check = REFRESH["check"]
REGION = "us-east-1"


@contextmanager
def simulated():
    from moto import mock_aws
    import boto3

    local = dict(
        PATH=os.environ["PATH"],
        AWS_DEFAULT_REGION=REGION,
        AWS_EC2_METADATA_DISABLED="true",
    )
    with (
        tempfile.TemporaryDirectory() as home,
        patch.dict(os.environ, dict(local, HOME=home), clear=True),
        patch("socket.socket.connect", side_effect=RuntimeError("no network allowed")),
        mock_aws(),
    ):
        session = boto3.Session(
            aws_access_key_id="testing",
            aws_secret_access_key="testing",
            region_name=REGION,
        )
        yield {k: session.client(k) for k in ("ec2", "sts", "iam", "s3")}


def exercise(api, root):
    iam = api["iam"]
    s3 = api["s3"]
    ec2 = api["ec2"]
    scope = api["sts"].get_caller_identity()["Account"]
    check(scope == "123456789012", "expected simulated account")
    s3.create_bucket(Bucket="inventory-demo")
    trust = dict(
        Version="2012-10-17",
        Statement=[
            dict(
                Action="sts:AssumeRole",
                Effect="Allow",
                Principal={"Service": "ec2.amazonaws.com"},
            )
        ],
    )
    iam.create_role(RoleName="demo", AssumeRolePolicyDocument=json.dumps(trust))
    policy = iam.create_policy(
        PolicyName="ReadDemo",
        PolicyDocument=json.dumps(
            dict(
                Version="2012-10-17",
                Statement=[
                    dict(
                        Action="s3:ListBucket",
                        Effect="Allow",
                        Resource="arn:aws:s3:::inventory-demo",
                    )
                ],
            )
        ),
    )["Policy"]["Arn"]
    iam.attach_role_policy(RoleName="demo", PolicyArn=policy)
    profile = iam.create_instance_profile(InstanceProfileName="demo")[
        "InstanceProfile"
    ]["Arn"]
    iam.add_role_to_instance_profile(InstanceProfileName="demo", RoleName="demo")
    vm = ec2.run_instances(
        ImageId="ami-12345678",
        InstanceType="t3.micro",
        MinCount=1,
        MaxCount=1,
        IamInstanceProfile={"Arn": profile},
    )["Instances"][0]["InstanceId"]
    minimum = {k: 1 for k in (*AWS["KINDS"], *AWS["COMPUTE"])}
    plan = dict(
        provider="aws",
        scopes={
            scope: dict(
                minimum=minimum,
                options={"regions": [REGION]},
                owners={
                    "inventory-demo": "group:demo",
                    REGION + "/" + vm: "group:demo",
                },
            )
        },
    )

    def invoke(command, service, op, *args):
        check(
            command == "aws"
            and args[-5:] == ("--profile", scope, "--no-cli-pager", "--output", "json"),
            "unexpected CLI arguments",
        )
        fields = {"--role-name": "RoleName", "--bucket": "Bucket"}
        argv = dict(zip(args[:-5:2], args[1:-5:2], strict=True))
        check(argv.pop("--region", REGION) == REGION, "unexpected region")
        client = api["s3" if service == "s3api" else service]
        response = getattr(client, op.replace("-", "_"))(
            **{fields[k]: v for k, v in argv.items()}
        )
        return json.loads(json.dumps(response, default=str))

    def capture(module, settings):
        with patch.dict(HOST["capture"].__globals__, command=invoke):
            return HOST["capture"](module, settings)

    with REFRESH["store"](root) as db:

        def run(approve=None):
            return REFRESH["publish"](
                db, {"aws": plan}, collect=capture, approve=approve
            )

        first = run()
        check(first["resources"] == 2 and not first["findings"], "unexpected inventory")

        def grants():
            return [
                r for r in REFRESH["latest"](db)[1]["records"] if r.startswith("grant:")
            ]

        check(len(grants()) == 1 and policy in grants()[0], "missing policy grant")
        iam.detach_role_policy(RoleName="demo", PolicyArn=policy)
        held = run()
        check(held["status"] == "held" and len(grants()) == 1, "unreviewed deletion")
        accepted = run(held["review"])
        check(accepted["status"] == "published" and not grants(), "grant retained")
        iam.attach_role_policy(RoleName="demo", PolicyArn=policy)
        restored = run()
        check(
            restored["status"] == "published" and len(grants()) == 1, "restore failed"
        )
        return dict(
            services=sorted(api),
            resources=2,
            grants=[1, 1, 0, 1],
            status=[r["status"] for r in (first, held, accepted, restored)],
        )


if __name__ == "__main__":
    with simulated() as api, tempfile.TemporaryDirectory() as folder:
        print(json.dumps(exercise(api, Path(folder)), indent=2))
