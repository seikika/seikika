"""Check scoped catalog membership against synthetic or pinned fixture identities."""

import argparse
import ast
import hashlib
import json
from pathlib import Path
import re
import runpy
import time

from fixtures import ROOT

HERE = Path(__file__).resolve().parent
R = runpy.run_path(str(ROOT / "integrations/cloud/refresh.py"))
CAT = runpy.run_path(str(ROOT / "integrations/cloud/packages/cloud-catalog/collect.py"))
PROFILES = CAT["PROFILES"]
REGISTRY = R["decode"]((HERE / "providers.json").read_bytes())
CASES = REGISTRY["cases"]
check = R["check"]


def digest(data):
    return hashlib.sha256(data).hexdigest()


def declarations(data):
    bindings = {}
    for item in ast.parse(data).body:
        if isinstance(item, ast.Assign) and len(item.targets) == 1:
            target = item.targets[0]
        elif isinstance(item, ast.AnnAssign):
            target = item.target
        else:
            continue
        if isinstance(target, ast.Name):
            bindings[target.id] = item.value
    return bindings


def projected(data, source, selector, key):
    """Read only selected literal fields. Never import or execute the fixture."""
    if source == "zizmor":
        return sorted({r[key] for r in R["decode"](data)})
    bindings = declarations(data)

    def resolve(node):
        return bindings[node.id] if isinstance(node, ast.Name) else node

    def field(node, name):
        node = resolve(node)
        if isinstance(node, ast.Call) and isinstance(node.func, ast.Name):
            if node.func.id == "Server":
                return next(v.value for v in node.keywords if v.arg == name)
            if node.func.id == "MockConnectApplication":
                node = node.args[0]
        check(isinstance(node, ast.Dict), "expected mapping")
        (result,) = [
            v
            for k, v in zip(node.keys, node.values)
            if isinstance(k, ast.Constant) and k.value == name
        ]
        return result

    symbol, *path = selector.split(".")
    nodes = [bindings[symbol]]
    for part in path:
        if part == "*":
            nodes = [v for node in nodes for v in resolve(node).elts]
        else:
            nodes = [resolve(field(node, part)) for node in nodes]
    if source == "bigfix":
        return re.findall(r"<ID>([0-9]+)</ID>", ast.literal_eval(nodes[0]))
    if source in {"bbot", "docker_scout", "langsmith"}:
        return [ast.literal_eval(nodes[0])]
    if source == "lastpass":
        return [ast.literal_eval(k) for k in nodes[0].keys]
    values = []
    for group in nodes:
        for node in group.elts if isinstance(group, ast.List) else [group]:
            value = resolve(field(node, key))
            if source == "onepassword":
                check(
                    isinstance(value, ast.Call) and value.func.id == "_id",
                    "unexpected fixture helper",
                )
                values.append(ast.literal_eval(value.args[0]).ljust(26, "0"))
            else:
                values.append(ast.literal_eval(value))
    return values


def read_case(base, source):
    case = CASES[source]
    data = (base / "tests/data" / case["fixture"]).read_bytes()
    check(digest(data) == case["sha256"], "upstream fixture drift")
    check(
        (base / "tests/integration/cartography/intel" / case["reference"]).is_file(),
        "missing related test",
    )
    return data


def fixture(base, source):
    case = CASES[source]
    ids = projected(
        read_case(base, source), source, case["selector"], PROFILES[source]["key"]
    )
    check(len(ids) == case["count"], "fixture cardinality drift")
    return ids


def page(source, account, values, total, cursor=None, after=None):
    key = PROFILES[source]["key"]
    return dict(
        source=source,
        account=account,
        items=[{key: v} for v in values],
        total=total,
        cursor=cursor,
        next=after,
    )


def synthetic(source):
    return [1, 2] if PROFILES[source]["type"] == "integer" else ["same", "other"]


def inventory(base=None):
    baseline = R["decode"]((HERE / "readiness.json").read_bytes())
    gaps = {
        k
        for k, row in baseline["modules"].items()
        if row["stage"] == "input" and row["evidence"] == "unverified"
    }
    check(gaps == CASES.keys() == PROFILES.keys(), "profile roster drift")
    targets = {}
    scopes = {}
    expected = {}
    for source, profile in PROFILES.items():
        values = fixture(base, source) if base else synthetic(source)
        for account in ["trial"] if base else ["east", "west"]:
            scope = f"{source}.{account}"
            n = len(values)
            responses = (
                [page(source, account, values, n)]
                if n == 1
                else [
                    page(source, account, values[:1], n, after="more"),
                    page(source, account, values[1:], n, cursor="more"),
                ]
            )
            scopes[scope] = CAT["pages"](source, account, responses)
            if source == "bitbucket":
                values = [v.strip("{}") for v in values]
            # Only one resource has an assigned owner per scope.
            targets[scope] = dict(
                minimum=dict(items=n), owners={str(values[0]): "platform"}
            )
            expected[scope] = [
                f"cloud-resource:catalog/{scope}/{profile['kind']}/{v}" for v in values
            ]
    plan = dict(provider="catalog", scopes=targets)
    snapshot = dict(provider="catalog", scopes=scopes, observed=time.time())
    return plan, snapshot, expected


def cloudflare(base):
    """Replay DNS, bucket jurisdictions and deployed rules with no live fallback."""
    cf = R["adapter"]("cloudflare")
    fixtures = {}
    literals = {}

    class Literals(ast.NodeTransformer):
        def visit_Name(self, node):
            return literals[node.id]

    for name, expected in REGISTRY["cloudflare"].items():
        data = (base / "tests/data/cloudflare" / (name + ".py")).read_bytes()
        check(digest(data) == expected, "Cloudflare fixture drift")
        for var, expr in declarations(data).items():
            if var == "CLOUDFLARE_R2_BUCKETS":
                continue
            literals[var] = Literals().visit(expr)
            fixtures[var] = ast.literal_eval(literals[var])
    buckets = fixtures["CLOUDFLARE_R2_BUCKETS_BY_JURISDICTION"]
    custom = fixtures["CLOUDFLARE_R2_CUSTOM_DOMAINS"]
    scope = "a" * 32
    zone = next(
        domain["zoneId"]
        for group in custom.values()
        for domain in group
        if domain["enabled"]
    )
    account = "accounts/" + scope
    prefix = "zones/" + zone
    api = {
        account: {"id": scope},
        "zones": [
            dict(
                account=dict(id=scope), id=zone, name="example.invalid", status="active"
            )
        ],
        prefix + "/dns_records": fixtures["CLOUDFLARE_DNSRECORDS"],
    }
    for path, level in [(account, "ACCOUNT"), (prefix, "ZONE")]:
        key = path + "/rulesets"
        api[key] = fixtures["CLOUDFLARE_" + level + "_RULESETS"]
        for row in api[key]:
            rid = row["id"]
            if rid in fixtures["CLOUDFLARE_RULESET_RULES"]:
                api[key + "/" + rid] = dict(
                    row, rules=fixtures["CLOUDFLARE_RULESET_RULES"][rid]
                )
    for j, entries in buckets.items():
        api[j, account + "/r2/buckets"] = dict(buckets=entries)
        for entry in entries:
            name = entry["name"]
            key = account + "/r2/buckets/" + name + "/domains/"
            api[j, key + "managed"] = fixtures["CLOUDFLARE_R2_MANAGED_DOMAINS"][j, name]
            api[j, key + "custom"] = dict(domains=custom[j, name])

    def get(path, query, j):
        data = api[j, path] if j else api[path]
        info = {}
        if "page" in query:
            info = dict(count=len(data), total_count=len(data), page=1, total_pages=1)
        return dict(success=True, result=data, result_info=info)

    opts = dict(features=["dns", "r2", "rules"], jurisdictions=["default", "eu"])
    raw = cf["collect"](cf["Reader"](get), scope, **opts)
    minimum = dict.fromkeys(cf["KINDS"], 0)
    minimum.update(bucket=3, record=2)
    plan = dict(
        provider="cloudflare", scopes={scope: dict(options=opts, minimum=minimum)}
    )
    snapshot = dict(provider="cloudflare", observed=time.time(), scopes={scope: raw})
    item = R["evaluate"]({"cloudflare": plan}, {"cloudflare": snapshot})
    expected = {
        f"bucket/{j}/{name}": ("public" if row["enabled"] else "private")
        for (j, name), row in fixtures["CLOUDFLARE_R2_MANAGED_DOMAINS"].items()
    }
    check(
        {b["key"]: b["state"] for b in raw["bucket"]} == expected,
        "jurisdiction mismatch",
    )
    check({r["state"] for r in raw["record"]} == {"A", "CNAME"}, "record mismatch")
    check(
        len(raw["ruleset"]) == 6 and len(raw["rule"]) == 8, "deployment roster changed"
    )
    managed = fixtures["MANAGED_RULESET_ID"]
    bot = fixtures["BOT_RULESET_ID"]
    executions = {
        row["key"].split("/")[-1]: row["targets"]
        for row in raw["rule"]
        if row["state"].endswith("-execute")
    }
    check(
        executions
        == {
            fixtures["ACCOUNT_EXECUTE_RULE_ID"]: [f"ruleset/{scope}/{managed}"],
            fixtures["ZONE_EXECUTE_RULE_ID"]: [f"ruleset/{zone}/{managed}"],
            fixtures["ZONE_EXECUTE_BOT_RULE_ID"]: [f"ruleset/{zone}/{bot}"],
            fixtures["ZONE_DISABLED_EXECUTE_RULE_ID"]: [],
        },
        "deployed targets differ",
    )
    check(
        not any(fixtures["OWASP_RULESET_ID"] in row["key"] for row in raw["ruleset"]),
        "disabled target included",
    )
    return dict(
        records=len(raw["record"]),
        buckets=len(raw["bucket"]),
        rules=len(raw["rule"]),
        rulesets=len(raw["ruleset"]),
        links=len(item["links"]),
    )


def transforms(base):
    """Compare native IDs only. This does not exercise loaders or provider APIs."""
    from importlib.metadata import version

    check(version("cartography") == "0.145.0", "use the pinned wheel")
    from cartography.intel.airbyte.connections import transform as connections
    from cartography.intel.bitbucket.projects import transform_projects
    from cartography.intel.circleci.organizations import transform as organizations
    from cartography.intel.digitalocean.compute import transform_droplets
    from cartography.intel.gitlab.groups import transform_groups
    from cartography.intel.supabase.organizations import transform_organizations

    def raw(source):
        symbol, *parts = CASES[source]["selector"].split(".")
        payload = ast.literal_eval(declarations(read_case(base, source))[symbol])
        for part in parts:
            payload = payload[part]
        return payload

    droplets = transform_droplets(raw("digitalocean"), "trial", {})
    return {
        "airbyte": [r["connectionId"] for r in connections(raw("airbyte"))[0]],
        "bitbucket": [r["id"] for r in transform_projects(raw("bitbucket"))],
        "circleci": [r["id"] for r in organizations(raw("circleci"))],
        "digitalocean": [r["id"] for group in droplets.values() for r in group],
        "gitlab": [
            r["id"]
            for r in transform_groups(raw("gitlab"), 100, "https://gitlab.example.com")
        ],
        "supabase": [
            r["organization_id"] for r in transform_organizations(raw("supabase"), [])
        ],
    }


def compare(base=None, paired=False):
    check(not paired or base is not None, "--transforms requires --upstream")
    reference = transforms(base) if paired else {}
    plan, snapshot, expected = inventory(base)
    doc = R["report"]({"catalog": plan}, {"catalog": snapshot})
    stamps = R["LEDGER"]["reconcile"](doc, time.time())
    check(
        set(stamps) == {"cloud-scope:catalog/" + k for k in expected}, "scope mismatch"
    )
    scores = doc["scores"]["cloud-resource"]
    check(
        set(scores) == {uid for ids in expected.values() for uid in ids},
        "identity mismatch",
    )
    for scope, ids in expected.items():
        for i, uid in enumerate(ids):
            row = scores[uid]
            check(
                row["rules"]["accountable"] == ("pass" if i == 0 else "fail"),
                "owner mismatch",
            )
            check(row["rules"]["scoped"] == "pass", "wrong scope membership")
        if base:
            source = scope.split(".", 1)[0]
            actual = sorted(
                k
                for k in scores
                if k.startswith("cloud-resource:catalog/" + scope + "/")
            )
            if source in reference:
                check(
                    sorted(v.rsplit("/", 1)[1] for v in actual)
                    == sorted(map(str, reference[source])),
                    "transform mismatch for " + source,
                )
            check(
                digest(R["encode"](actual).encode()) == CASES[source]["identities"],
                "registered identity drift",
            )
    return dict(
        inputStages=len(CASES),
        pairedTransforms=sorted(reference),
        cloudflare=cloudflare(base) if base else None,
        scopes=len(stamps),
        resources=len(scores),
        inputs="upstream fixtures" if base else "synthetic pages",
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--upstream", type=Path, help="Cartography checkout at " + REGISTRY["commit"]
    )
    parser.add_argument(
        "--transforms",
        action="store_true",
        help="compare six native ID lists with Cartography 0.145.0",
    )
    args = parser.parse_args()
    print(json.dumps(compare(args.upstream, args.transforms)))
