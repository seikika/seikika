"""Score live or proposed Kubernetes Services with the same protected portal."""

import argparse
import json
from pathlib import Path
import runpy
import os
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
KUBE = runpy.run_path(str(HERE / "packages/cloud-kubernetes/collect.py"))
HOST = runpy.run_path(str(HERE / "packages/cloud-inventory/collect.py"))
TYPES = {"kubernetes_service", "kubernetes_service_v1"}
OPAQUE = {"kubernetes_manifest", "helm_release", "kubectl_manifest"}
PROVIDER = "registry.terraform.io/hashicorp/kubernetes"


class ReviewRequired(ValueError):
    """An actionable, public error that contains no plan values."""


def inventory(plan, snapshot):
    for row in HOST["replay"](KUBE, plan, snapshot, time.time()):
        if row["kind"] == "service":
            data = row["data"]
            yield data["id"], data["mode"], data["costCenter"]


def resources(module):
    yield from module.get("resources", [])
    for child in module.get("child_modules", []):
        yield from resources(child)


def unknown(value):
    if isinstance(value, dict):
        return any(map(unknown, value.values()))
    if isinstance(value, list):
        return any(map(unknown, value))
    return value is not False


def block(values, key):
    rows = values[key]
    if not isinstance(rows, list) or len(rows) != 1 or not isinstance(rows[0], dict):
        raise ReviewRequired("missing or ambiguous service block")
    return rows[0]


def reconcile(plan, types, provider, opaque):
    if (
        plan["format_version"].split(".")[0] != "1"
        or plan.get("errored") is not False
        or plan.get("complete") is not True
        or plan.get("deferred_changes")
    ):
        raise ReviewRequired("need a complete Terraform plan")
    planned = {}
    for row in resources(plan["planned_values"]["root_module"]):
        if row["mode"] == "data":
            continue
        if row["type"] in opaque:
            raise ReviewRequired("opaque resources require a separate review")
        if row["type"] in types:
            if row["mode"] != "managed":
                raise ReviewRequired("unsupported resource mode")
            if row["address"] in planned:
                raise ReviewRequired("duplicate planned address")
            planned[row["address"]] = row
    seen = set()
    for row in plan["resource_changes"]:
        if row["mode"] == "data":
            continue
        if row["type"] in opaque:
            raise ReviewRequired("opaque resources require a separate review")
        if row["type"] not in types:
            continue
        address = row["address"]
        change = row["change"]
        if row["mode"] != "managed" or address in seen:
            raise ReviewRequired("duplicate address or unsupported resource mode")
        seen.add(address)
        actions = change["actions"]
        if actions == ["delete"] and change["after"] is None:
            if address in planned:
                raise ReviewRequired("deleted service remains in planned values")
            continue
        if actions not in (
            ["no-op"],
            ["create"],
            ["update"],
            ["delete", "create"],
            ["create", "delete"],
        ):
            raise ReviewRequired("unsupported service change")
        if address not in planned:
            raise ReviewRequired("changed service missing from planned values")
        target = planned.pop(address)
        if (
            row["provider_name"] != provider
            or target.get("provider_name") != provider
            or target["type"] != row["type"]
            or change["after"] != target["values"]
        ):
            raise ReviewRequired("unreconciled service")
        yield address, change
    if planned:
        raise ReviewRequired("missing changes for planned resources")


def proposed(plan):
    for address, change in reconcile(plan, TYPES, PROVIDER, OPAQUE):
        for key, field in (("metadata", "labels"), ("spec", "type")):
            flags = change["after_unknown"].get(key, False)
            if flags is not False and unknown(
                block({key: flags}, key).get(field, False)
            ):
                raise ReviewRequired(f"service has unknown {field}")
        after = change["after"]
        labels = block(after, "metadata").get("labels")
        if labels is not None and not isinstance(labels, dict):
            raise ReviewRequired("invalid labels")
        yield address, block(after, "spec")["type"], KUBE["cost_center"](labels)


def score(rows):
    messages = {}
    for title, mode, center in rows:
        if (
            not isinstance(title, str)
            or not title
            or mode not in {"LoadBalancer", "ClusterIP", "ExternalName", "NodePort"}
            or not isinstance(center, str)
        ):
            raise ReviewRequired("incomplete service evidence")
        if title in messages:
            raise ReviewRequired("duplicate service")
        uid = f"service:{len(messages)}"
        messages[title] = HOST["record"](
            "service", uid, title=title, mode=mode, costCenter=center
        )
    if not messages:
        raise ReviewRequired("no supported service evidence")
    return evaluate(
        messages,
        (HERE / "chargeback.yaml").read_text(),
        "chargeback",
        "approved-center",
    )


def evaluate(messages, manifest, card, rule):
    """Reconcile each rule decision with its input identity and finding evidence."""
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        (root / "seikika.yaml").write_text(manifest)
        (root / "services.ndjson").write_text(
            "".join(json.dumps(m) + "\n" for m in messages.values())
        )
        report = HOST["decode"](
            subprocess.check_output(
                ["seikika", "report", ".", "-o", "json"],
                cwd=root,
                timeout=60,
                env=dict(
                    PATH=os.environ["PATH"],
                    HOME=folder,
                    LANG="C.UTF-8",
                    SEIKIKA_STATE_DIR=str(root / "state"),
                ),
            )
        )
    scores = report["scores"][card]
    if (
        report["format"] != "seikika-report/v1"
        or report["portal"] != card
        or report["fixtures"] is not False
        or report["skippedConnectors"] != []
        or set(report["results"][card]) != set(scores)
        or set(scores) != {m["externalId"] for m in messages.values()}
    ):
        raise ReviewRequired("incomplete report")
    result = {}
    for title, message in messages.items():
        uid = message["externalId"]
        row = scores[uid]
        summary = report["results"][card][uid]
        status = row["rules"][rule]
        if status not in ("pass", "fail") or len(row["rules"]) != 1:
            raise ReviewRequired("undecided service")
        failed = status == "fail"
        if (
            row["level"] != summary["level"]
            or row["level"] != ("none" if failed else "bronze")
            or summary.get("failing", {}) != ({rule: 1} if failed else {})
            or row.get("evidence", {}) != ({rule: [title]} if failed else {})
        ):
            raise ReviewRequired("conflicting service decisions")
        result[title] = status
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", choices=["inventory", "terraform"])
    parser.add_argument("input", type=Path)
    parser.add_argument("--plan", type=Path, help="protected inventory coverage plan")
    args = parser.parse_args()
    if (args.source == "inventory") != bool(args.plan):
        parser.error("--plan is required only with inventory")
    try:
        doc = HOST["decode"](
            sys.stdin.buffer.read()
            if str(args.input) == "-"
            else args.input.read_bytes()
        )
        results = score(
            inventory(HOST["decode"](args.plan.read_bytes()), doc)
            if args.plan
            else proposed(doc)
        )
    except ReviewRequired as exc:
        print(json.dumps({"status": "unknown", "reason": str(exc)}))
        return 2
    except (
        RecursionError,
        OverflowError,
        ValueError,
        AttributeError,
        TypeError,
        KeyError,
        OSError,
        subprocess.SubprocessError,
    ):
        print(
            json.dumps(
                {
                    "status": "unknown",
                    "reason": "Check coverage, inputs and connector health.",
                }
            )
        )
        return 2
    failures = "fail" in results.values()
    print(
        json.dumps(
            dict(
                status="fail" if failures else "pass",
                services=results,
                standard="chargeback.yaml#approved-center",
            )
        )
    )
    return int(failures)


if __name__ == "__main__":
    raise SystemExit(main())
