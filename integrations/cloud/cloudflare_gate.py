"""Apply the deployed Worker observability scorecard to a full Terraform v5 provider plan."""

import argparse
import json
from pathlib import Path
import re
import sys
import tomllib

import yaml

from gate import HOST, HERE, ReviewRequired, evaluate, reconcile, unknown

PROVIDER = "registry.terraform.io/cloudflare/cloudflare"
TYPES = {"cloudflare_workers_script"}
OPAQUE = {
    "cloudflare_worker_script",
    "cloudflare_workers_version",
    "cloudflare_workers_deployment",
    "cloudflare_workers_worker_version",
    "cloudflare_workers_worker",
    "cloudflare_workers_deployments",
}
CARD = "cloudflare-observability"


def manifest():
    # Use the same scorecard as the inventory package. Only pass the decision fields.
    fragment = HERE / "packages/cloud-cloudflare/fragments/connector.yaml"
    source = yaml.safe_load(fragment.read_text())
    return yaml.safe_dump(
        dict(
            apiVersion="seikika.com/v1alpha1",
            portal=dict(name=CARD, owner="group:platform", seikika="0.1"),
            connectors=[
                dict(
                    name="candidate",
                    package="builtin:runner",
                    runtime="in-image",
                    config=dict(
                        root=".",
                        jobs=[
                            dict(
                                name="workers",
                                command=["cat", "services.ndjson"],
                                parse="ndjson",
                                kinds=["script"],
                            )
                        ],
                    ),
                    records=["script"],
                    freshness={"script": "15m"},
                )
            ],
            kinds=[
                dict(
                    name="CloudflareAsset",
                    identityFrom=["connector:candidate"],
                    sources={"default": ["connector:candidate"]},
                    fields={
                        k: {"type": "string"} for k in ("title", "category", "state")
                    },
                    map=[
                        {
                            "from": "candidate/script",
                            "id": "record.id",
                            "set": "{'title': record.title, 'category': record.category, 'state': record.state}",
                        }
                    ],
                )
            ],
            scorecards=source["scorecards"],
        )
    )


def score(plan, scope):
    if not re.fullmatch(r"[0-9a-f]{32}", scope):
        raise ReviewRequired("invalid scope")
    scripts = set()
    messages = {}
    for address, change in reconcile(plan, TYPES, PROVIDER, OPAQUE):
        after = change["after"]
        flags = change["after_unknown"]
        obs = flags.get("observability", False)
        if (
            unknown(flags.get("account_id", False))
            or unknown(flags.get("script_name", False))
            or (
                obs is not False
                and (not isinstance(obs, dict) or unknown(obs.get("enabled", False)))
            )
        ):
            raise ReviewRequired("unresolved script")
        name = after["script_name"]
        if (
            not isinstance(address, str)
            or not address
            or not isinstance(name, str)
            or not name.strip()
            or name in scripts
            or after["account_id"] != scope
        ):
            raise ReviewRequired("unreconciled script")
        scripts.add(name)
        options = after.get("observability")
        enabled = options["enabled"] if options is not None else False
        if type(enabled) is not bool:
            raise ReviewRequired("ambiguous telemetry")
        messages[address] = HOST["record"](
            "script",
            f"script:{len(scripts)}",
            title=address,
            category="script",
            state="enabled" if enabled else "disabled",
        )
    if not scripts:
        raise ReviewRequired("no scripts")
    return evaluate(messages, manifest(), CARD, "worker-telemetry")


def wrangler(data, scope, name, environment=None):
    """Evaluate a fully specified deployment. Reject ambiguous config inheritance."""
    if not re.fullmatch(r"[0-9a-f]{32}", scope) or not re.fullmatch(
        r"[a-z0-9][a-z0-9-]{0,62}", name
    ):
        raise ReviewRequired("invalid target")
    if environment is not None:
        data = data["env"][environment]
    elif data.get("env"):
        raise ReviewRequired("select one explicit deployment environment")
    if data.get("account_id") != scope or data.get("name") != name:
        raise ReviewRequired("wrong target")
    if environment is not None and "observability" not in data:
        raise ReviewRequired("inherited setting")
    enabled = data.get("observability", {}).get("enabled", False)
    if type(enabled) is not bool:
        raise ReviewRequired("invalid observability flag")
    message = HOST["record"](
        "script",
        "script:1",
        title=name,
        category="script",
        state="enabled" if enabled else "disabled",
    )
    return evaluate({name: message}, manifest(), CARD, "worker-telemetry")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--account", required=True)
    parser.add_argument("plan", type=Path)
    parser.add_argument("--wrangler", choices=["toml", "json"])
    parser.add_argument("--worker")
    parser.add_argument("--environment")
    args = parser.parse_args()
    try:
        data = (
            sys.stdin.buffer.read() if str(args.plan) == "-" else args.plan.read_bytes()
        )
        if args.wrangler:
            config = (
                tomllib.loads(data.decode())
                if args.wrangler == "toml"
                else HOST["decode"](data)
            )
            results = wrangler(config, args.account, args.worker, args.environment)
        elif args.worker or args.environment:
            raise ReviewRequired("unexpected Wrangler settings")
        else:
            results = score(HOST["decode"](data), args.account)
    except Exception:
        print(
            json.dumps(
                dict(
                    status="unknown",
                    reason="Check scope, planned Workers and reporting health.",
                )
            )
        )
        return 2
    bad = "fail" in results.values()
    print(
        json.dumps(
            dict(
                status="fail" if bad else "pass",
                scripts=results,
                standard=CARD + "#worker-telemetry",
            )
        )
    )
    return int(bad)


if __name__ == "__main__":
    raise SystemExit(main())
