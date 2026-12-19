"""GCS bucket inventory by project number."""

PROVIDER = "gcp"
OPTIONS = ("iam",)
KINDS = ("buckets",)


def extra_kinds(target):
    enabled = target.get("options", {}).get("iam", False)
    if type(enabled) is not bool:
        raise ValueError("iam must be boolean")
    return ["assignments"] if enabled else []


def fetch(run, scope, iam=False):
    data = {
        "buckets": run(
            "gcloud",
            "storage",
            "buckets",
            "list",
            "--project",
            scope,
            "--raw",
            "--format=json",
            "--quiet",
        )
    }
    if iam:
        policy = run(
            "gcloud", "projects", "get-iam-policy", scope, "--format=json", "--quiet"
        )
        if policy.get("nextPageToken"):
            raise ValueError("unfinished project IAM page")
        data["assignments"] = policy["bindings"]
    return data


def counts(raw, iam=False):
    if type(iam) is not bool or iam != ("assignments" in raw):
        raise ValueError("assignment scope mismatch")
    if raw.get("nextPageToken"):
        raise ValueError("unfinished GCS page")
    return {
        kind: len(raw[kind]) for kind in (KINDS + ("assignments",) if iam else KINDS)
    }


def normalize(scope, raw, owners):
    for bucket in raw["buckets"]:
        if str(bucket["projectNumber"]) != scope:
            raise ValueError("bucket outside project")
        yield "bucket", bucket["name"], bucket["name"], bucket["location"]


def assignments(scope, raw):
    for assignment in raw.get("assignments", []):
        if assignment.get("condition"):
            raise ValueError("conditional grants need separate interpretation")
        if not isinstance(assignment["members"], list) or not assignment["members"]:
            raise ValueError("invalid IAM members")
        for member in assignment["members"]:
            yield member, assignment["role"], assignment["role"], scope
