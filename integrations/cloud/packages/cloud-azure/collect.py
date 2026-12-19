"""Azure storage account inventory, one subscription per scope."""

PROVIDER = "azure"
OPTIONS = ("iam",)
KINDS = ("accounts",)


def extra_kinds(target):
    enabled = target.get("options", {}).get("iam", False)
    if type(enabled) is not bool:
        raise ValueError("iam must be boolean")
    return ["assignments"] if enabled else []


def fetch(run, scope, iam=False):
    data = {
        "accounts": run(
            "az",
            "storage",
            "account",
            "list",
            "--subscription",
            scope,
            "--output",
            "json",
        )
    }
    if iam:
        assignments = run(
            "az",
            "role",
            "assignment",
            "list",
            "--all",
            "--subscription",
            scope,
            "--output",
            "json",
            "--fill-principal-name",
            "false",
        )
        data["assignments"] = [
            {
                k: a.get(k)
                for k in ("id", "principalId", "roleDefinitionId", "scope", "condition")
            }
            for a in assignments
        ]
    return data


def counts(raw, iam=False):
    if type(iam) is not bool or iam != ("assignments" in raw):
        raise ValueError("assignment scope mismatch")
    if raw.get("nextLink"):
        raise ValueError("unfinished Azure page")
    return {
        kind: len(raw[kind]) for kind in (KINDS + ("assignments",) if iam else KINDS)
    }


def normalize(scope, raw, owners):
    for account in raw["accounts"]:
        uid = account["id"].lower()
        if not uid.startswith(f"/subscriptions/{scope.lower()}/"):
            raise ValueError("storage account outside subscription")
        yield "storage-account", uid, account["name"], account["location"]


def assignments(scope, raw):
    for assignment in raw.get("assignments", []):
        if assignment.get("condition"):
            raise ValueError("conditional grants need separate interpretation")
        boundary = assignment["scope"].lower()
        if not (boundary + "/").startswith(f"/subscriptions/{scope.lower()}/"):
            raise ValueError("grant outside subscription")
        yield (
            assignment["principalId"],
            assignment["id"],
            assignment["roleDefinitionId"],
            boundary,
        )
