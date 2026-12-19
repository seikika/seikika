"""Read general purpose buckets and optional regional compute topology."""

import re

PROVIDER = "aws"
OPTIONS = ("regions",)
KINDS = ("Buckets",)
RESOURCES = ("Buckets", "Instances")


NETWORK = ("Vpcs", "Subnets", "SecurityGroups", "Instances")
COMPUTE = ("Roles", "InstanceProfiles", *NETWORK)


def extra_kinds(target):
    regions = target.get("options", {}).get("regions")
    if "regions" not in target.get("options", {}):
        return ()
    if (
        not isinstance(regions, list)
        or not regions
        or not all(isinstance(r, str) for r in regions)
        or len(set(regions)) != len(regions)
        or any(not re.fullmatch(r"[a-z]+(-[a-z]+)+-[0-9]+", r) for r in regions)
    ):
        raise ValueError("declare distinct AWS regions")
    return COMPUTE


def complete(page):
    if any(
        page.get(k)
        for k in ("IsTruncated", "ContinuationToken", "NextToken", "NextMarker")
    ):
        raise ValueError("unfinished AWS page")
    return page


def compute(aws, regions, scope):
    data = {k: [] for k in COMPUTE}
    for role in aws("iam", "list-roles")["Roles"]:
        policies = aws(
            "iam", "list-attached-role-policies", "--role-name", role["RoleName"]
        )
        data["Roles"].append(
            dict(
                Arn=role["Arn"],
                Policies=[p["PolicyArn"] for p in policies["AttachedPolicies"]],
            )
        )
    for profile in aws("iam", "list-instance-profiles")["InstanceProfiles"]:
        data["InstanceProfiles"].append(
            dict(Arn=profile["Arn"], Roles=[r["Arn"] for r in profile["Roles"]])
        )
    for region in regions:
        for kind, command, fields in [
            ("Vpcs", "describe-vpcs", ["VpcId"]),
            ("Subnets", "describe-subnets", ["SubnetId", "VpcId"]),
            ("SecurityGroups", "describe-security-groups", ["GroupId", "VpcId"]),
        ]:
            for item in aws("ec2", command, "--region", region)[kind]:
                data[kind].append(dict(Region=region, **{k: item[k] for k in fields}))
        for reservation in aws("ec2", "describe-instances", "--region", region)[
            "Reservations"
        ]:
            if reservation.get("OwnerId", scope) != scope:
                raise ValueError("EC2 reservation outside caller account")
            for vm in reservation["Instances"]:
                data["Instances"].append(
                    dict(
                        Region=region,
                        InstanceId=vm["InstanceId"],
                        SubnetId=vm["SubnetId"],
                        VpcId=vm["VpcId"],
                        Groups=[g["GroupId"] for g in vm["SecurityGroups"]],
                        Profile=vm.get("IamInstanceProfile", {}).get("Arn"),
                    )
                )
    data["Regions"] = regions
    return data


def fetch(run, scope, regions=None):
    def aws(*args):
        return complete(
            run("aws", *args, "--profile", scope, "--no-cli-pager", "--output", "json")
        )

    if aws("sts", "get-caller-identity")["Account"] != scope:
        raise ValueError("AWS profile returned a different account")
    data = aws("s3api", "list-buckets")
    for bucket in data["Buckets"]:
        region = (
            bucket.get("BucketRegion")
            or aws("s3api", "get-bucket-location", "--bucket", bucket["Name"])[
                "LocationConstraint"
            ]
        )
        bucket["Region"] = "eu-west-1" if region == "EU" else region or "us-east-1"
    if regions:
        data.update(compute(aws, regions, scope))
    return data


def counts(raw, regions=None):
    complete(raw)
    if regions != raw.get("Regions") or (
        not regions and any(k in raw for k in COMPUTE)
    ):
        raise ValueError("regional coverage mismatch")
    if regions and any(
        item["Region"] not in regions for k in NETWORK for item in raw[k]
    ):
        raise ValueError("unexpected AWS region")
    return {k: len(raw[k]) for k in (KINDS + COMPUTE if regions else KINDS)}


def principals(raw):
    return (role["Arn"] for role in raw.get("Roles", []))


def assignments(scope, raw):
    for role in raw.get("Roles", []):
        for arn in role["Policies"]:
            check_arn(arn, scope, "policy", managed=True)
            yield role["Arn"], arn, arn, scope


def check_arn(arn, scope, kind, managed=False):
    parts = arn.split(":", 5)
    if (
        len(parts) != 6
        or parts[0] != "arn"
        or not parts[1]
        or parts[2:4] != ["iam", ""]
        or parts[4] not in ([scope, "aws"] if managed else [scope])
        or not parts[5].startswith(kind + "/")
        or not parts[5].split("/")[-1]
    ):
        raise ValueError("invalid or out-of-scope IAM identity")


def normalize(scope, raw, owners):
    for bucket in raw["Buckets"]:
        yield "bucket", bucket["Name"], bucket["Name"], bucket["Region"]
    if "Regions" not in raw:
        return
    roles = set(principals(raw))
    for arn in roles:
        check_arn(arn, scope, "role")
    profiles = set()
    for profile in raw["InstanceProfiles"]:
        arn = profile["Arn"]
        check_arn(arn, scope, "instance-profile")
        if (
            not isinstance(profile["Roles"], list)
            or len(profile["Roles"]) > 1
            or not set(profile["Roles"]) <= roles
        ):
            raise ValueError("unresolved profile role")
        profiles.add(arn)
        yield record(
            "profile",
            scope,
            arn,
            roles=[f"principal:aws/{scope}/{r}" for r in profile["Roles"]],
        )
    for region in raw["Regions"]:
        yield from regional(scope, raw, region, profiles)


def record(kind, prefix, name, **fields):
    if not name:
        raise ValueError("empty AWS identity")
    uid = f"aws-{kind}:{prefix}/{name}"
    return dict(
        type="record",
        kind="aws-" + kind,
        externalId=uid,
        data=dict(id=uid, title=name, **fields),
    )


def regional(scope, raw, region, profiles):
    prefix = f"{scope}/{region}"

    def rows(kind):
        return (item for item in raw[kind] if item["Region"] == region)

    vpcs = set()
    for item in rows("Vpcs"):
        vpcs.add(item["VpcId"])
        yield record("vpc", prefix, item["VpcId"])
    networks = {"subnet": {}, "group": {}}
    for kind, collection, key in [
        ("subnet", "Subnets", "SubnetId"),
        ("group", "SecurityGroups", "GroupId"),
    ]:
        for item in rows(collection):
            vpc = item["VpcId"]
            if vpc not in vpcs:
                raise ValueError("unresolved VPC")
            networks[kind][item[key]] = vpc
            yield record(kind, prefix, item[key], vpc=f"aws-vpc:{prefix}/{vpc}")
    for vm in rows("Instances"):
        vpc = vm["VpcId"]
        if (
            not isinstance(vm["Groups"], list)
            or vpc not in vpcs
            or networks["subnet"].get(vm["SubnetId"]) != vpc
            or any(networks["group"].get(g) != vpc for g in vm["Groups"])
        ):
            raise ValueError("unresolved or inconsistent network")
        profile = vm["Profile"]
        if profile is not None and profile not in profiles:
            raise ValueError("unresolved instance profile")
        yield "instance", f"{region}/{vm['InstanceId']}", vm["InstanceId"], region
        yield record(
            "instance",
            prefix,
            vm["InstanceId"],
            subnet=f"aws-subnet:{prefix}/{vm['SubnetId']}",
            groups=[f"aws-group:{prefix}/{g}" for g in vm["Groups"]],
            profiles=[f"aws-profile:{scope}/{profile}"] if profile else [],
        )
