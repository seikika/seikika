"""Exercise the chargeback loop on a disposable local control plane and isolated Git repo."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from fixtures import ROOT, cluster, setup
from control_plane import demo

CLOUD = ROOT / "integrations/cloud"
LABEL = "billing.example.com/center"


def run(root, *args, data=None):
    return subprocess.check_output(args, cwd=root, input=data, text=True, timeout=180)


def decision(root, source, path, expected, subject=None):
    args = [sys.executable, "-B", CLOUD / "gate.py", source, path]
    if source == "inventory":
        args.extend(["--plan", "kubernetes-plan.json"])
    result = subprocess.run(args, cwd=root, text=True, capture_output=True, timeout=90)
    if result.returncode != expected:
        raise RuntimeError((result.returncode, result.stdout, result.stderr))
    outcome = json.loads(result.stdout)
    if expected == 2:
        if outcome["status"] != "unknown":
            raise ValueError("missing unknown decision")
        return dict(code=2, **outcome)
    rejected = {key for key, status in outcome["services"].items() if status != "pass"}
    culprit = subject or (
        "service:demo/shop-0/gateway"
        if source == "inventory"
        else "kubernetes_service_v1.extra"
    )
    if rejected != ({culprit} if expected else set()):
        raise ValueError("wrong subject rejected")
    return dict(code=result.returncode, **outcome)


def observe(root, expected):
    path = f"capture-{expected}.json"
    run(
        root,
        sys.executable,
        "-B",
        "cloud-inventory/collect.py",
        "--capture",
        "cloud-kubernetes/collect.py",
        "kubernetes-plan.json",
        path,
    )
    raw = json.loads((root / path).read_text())["scopes"]["demo"]
    (root / "kubernetes.json").write_bytes((root / path).read_bytes())
    report = json.loads(run(root, "seikika", "report", ".", "-o", "json"))
    scores = report["scores"]
    checks = {k: v["rules"]["review-access"] for k, v in scores["workload"].items()}
    if (
        checks
        != {
            "pod:demo/shop-0/" + k: v
            for k, v in (("api", "fail"), ("job", "pass"), ("orphan", "pass"))
        }
        or scores["cloud-coverage"]["cloud-scope:kubernetes/demo"]["rules"][
            "reconciled"
        ]
        != "pass"
    ):
        raise ValueError("unexpected live access paths or coverage")
    return dict(
        counts={k: len(v) for k, v in raw.items()},
        access=checks,
        gate=decision(root, "inventory", path, expected),
    )


def live(root):
    def kubectl(*args, data=None):
        return run(root, "kubectl", "--context", "demo", *args, data=data)

    if (
        kubectl(
            "config", "view", "--minify", "-o", "jsonpath={.clusters[0].cluster.server}"
        )
        != "https://127.0.0.1:16443"
    ):
        raise ValueError("only the dedicated local API is supported")
    raw = cluster()
    setup(root, {"kubernetes": ("demo", raw, {})})
    plan = root / "kubernetes-plan.json"
    config = json.loads(plan.read_text())
    config["scopes"]["demo"]["requiredIds"] = [
        "service:demo/shop-0/gateway",
        "pod:demo/shop-0/api",
    ]
    plan.write_text(json.dumps(config))
    kubectl("create", "namespace", "shop-0")
    for kind in ("ServiceAccount", "Role", "RoleBinding", "Pod", "Service"):
        for obj in raw[kind]:
            obj["apiVersion"] = (
                "rbac.authorization.k8s.io/v1" if kind.startswith("Role") else "v1"
            )
            obj["metadata"].pop("uid")
            obj["metadata"].pop("creationTimestamp")
            obj.pop("status", None)
            kubectl("create", "-f", "-", data=json.dumps(obj))
    before = observe(root, 1)
    kubectl("label", "service", "gateway", "-n", "shop-0", LABEL + "=checkout")
    after = observe(root, 0)
    return dict(before=before, after=after)


def terraform(root, import_gateway=False):
    def command(*args):
        return run(root, *args)

    def plan(expected, subject=None, *flags):
        command(
            "terraform",
            "plan",
            "-refresh=false",
            "-input=false",
            "-out=plan.bin",
            *flags,
        )
        doc = json.loads(command("terraform", "show", "-json", "plan.bin"))
        (root / "plan.json").write_text(json.dumps(doc))
        result = decision(root, "terraform", "plan.json", expected, subject)
        result["actions"] = {
            x["address"]: x["change"]["actions"] for x in doc["resource_changes"]
        }
        return result

    command("git", "init", "-q", "-b", "main")
    # Give the branch author guidance compiled from the same protected scorecard.
    command_text = run(
        ROOT,
        "seikika",
        "skills",
        "compile",
        "integrations/cloud/recipe.json",
        "--format",
        "review-rule",
    )
    if command_text != (CLOUD / "allocate-load-balancer.md").read_text():
        raise ValueError("agent guidance drifted from the standard")
    # The author sees a local copy. The gate still runs from the protected checkout.
    shutil.copytree(
        CLOUD, root / "integrations/cloud", ignore=shutil.ignore_patterns("__pycache__")
    )
    (root / "AGENTS.md").write_text(
        command_text.replace(
            "](chargeback.yaml)", "](integrations/cloud/chargeback.yaml)"
        )
    )
    (root / "provider.tf").write_text("""terraform {
  required_providers {
    kubernetes = { source = "hashicorp/kubernetes", version = "2.36.0" }
  }
}

provider "kubernetes" {
  host = "https://127.0.0.1:16443"
}
""")

    if import_gateway:
        provider = root / "provider.tf"
        provider.write_text(
            provider.read_text().replace(
                'host = "https://127.0.0.1:16443"',
                "config_path = " + json.dumps(os.environ["KUBECONFIG"]),
            )
        )

    def service(name, center=None):
        label = f'    labels    = {{ "{LABEL}" = "{center}" }}\n' if center else ""
        (
            root / f"{name}.tf"
        ).write_text(f'''resource "kubernetes_service_v1" "{name}" {{
  metadata {{
    name      = "{name}"
    namespace = "shop-0"
{label}  }}
  spec {{
    type     = "LoadBalancer"
    selector = {{ route = "edge" }}
    port {{ port = 80 }}
  }}
}}
''')

    service("gateway", "checkout")
    command("terraform", "init", "-backend=false", "-input=false")
    command(
        "git", "add", "AGENTS.md", "integrations/cloud", "provider.tf", "gateway.tf"
    )
    command(
        "git",
        "-c",
        "user.email=trial@example.invalid",
        "-c",
        "user.name=Trial",
        "commit",
        "-qm",
        "Allocate gateway",
    )
    if import_gateway:
        command(
            "terraform",
            "import",
            "-input=false",
            "kubernetes_service_v1.gateway",
            "shop-0/gateway",
        )
    baseline = plan(0)
    command("git", "switch", "-qc", "new-balancer")
    outcomes = {"main": baseline}
    if import_gateway:
        service("gateway")
        change = plan(1, "kubernetes_service_v1.gateway")
        if change["actions"]["kubernetes_service_v1.gateway"] != ["update"]:
            raise ValueError("expected an update to the imported gateway")
        outcomes["removeLabel"] = change
        service("gateway", "checkout")
        outcomes["deleteOnly"] = plan(2, None, "-destroy")
    service("extra")
    regression = plan(1)
    service("extra", "fulfillment")
    fixed = plan(0)
    extra = root / "extra.tf"
    extra.write_text(
        extra.read_text().replace('"fulfillment"', "terraform_data.center.id")
        + '\nresource "terraform_data" "center" {}\n'
    )
    unseen = plan(2)
    return dict(outcomes, newBalancer=regression, corrected=fixed, unknownBudget=unseen)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        if sys.argv[1:] == ["--terraform"]:
            print(json.dumps(terraform(root), indent=2))
        elif sys.argv[1:] == ["--disposable-demo"]:
            with demo():
                receipt = dict(live=live(root))
                with tempfile.TemporaryDirectory() as scratch:
                    receipt["terraform"] = terraform(Path(scratch), import_gateway=True)
            print(json.dumps(receipt, indent=2))
        else:
            raise SystemExit(
                "select --terraform or --disposable-demo (creates shop-0 on the demo API)"
            )
