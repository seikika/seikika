"""Rebuild the module inventory from an installed Cartography wheel without importing it."""

import argparse
import ast
from importlib.metadata import distribution
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASELINE = HERE / "readiness.json"
SYSTEM = {"ontology", "analysis", "create-indexes"}
EVIDENCE = {
    "cloudflare": "live subset, simulated full kind roster",
    "kubernetes": "disposable control plane subset",
    "aws": "Moto and synthetic subset",
    "syft": "local native JSON, Cargo graph",
    "trivy": "local package inventory, no findings or fixes",
    "aibom": "synthetic single-source instance-ID subset",
    "azure": "SDK pages and synthetic subset",
    "gcp": "SDK pages and synthetic subset",
}


def inventory():
    wheel = distribution("cartography")
    if wheel.version != "0.145.0":
        raise ValueError("audit against cartography==0.145.0")
    folder = Path(wheel.locate_file("cartography"))
    registry = ast.parse((folder / "sync.py").read_text())
    (entry,) = [
        n
        for n in registry.body
        if isinstance(n, ast.AnnAssign)
        and isinstance(n.target, ast.Name)
        and n.target.id == "TOP_LEVEL_MODULES"
    ]
    names = [ast.literal_eval(k) for k in entry.value.args[0].keys]
    if not (set(EVIDENCE) | SYSTEM) <= set(names) or len(names) != len(set(names)):
        raise ValueError("unexpected stage registry")
    modules = {}
    for name in sorted(names):
        labels = set()
        for path in (folder / "models" / name).rglob("*.py"):
            for node in ast.walk(ast.parse(path.read_text())):
                if (
                    isinstance(node, ast.AnnAssign)
                    and isinstance(node.target, ast.Name)
                    and node.target.id == "label"
                    and isinstance(node.value, ast.Constant)
                    and isinstance(node.value.value, str)
                ):
                    labels.add(node.value.value)
        package = "software" if name in ("syft", "trivy", "aibom") else name
        modules[name] = dict(
            stage="support" if name in SYSTEM else "input",
            distinctLiteralModelLabels=len(labels),
            package=(
                ROOT
                / "integrations/cloud/packages"
                / ("cloud-" + package)
                / "seikika-package.yaml"
            ).is_file(),
            adapter=package if name in EVIDENCE else None,
            rustConnector=(
                ROOT / "crates" / ("seikika-connector-" + name) / "Cargo.toml"
            ).is_file(),
            evidence=EVIDENCE.get(name, "unverified"),
        )
    return dict(
        cartography=wheel.version,
        registry="cartography/sync.py TOP_LEVEL_MODULES",
        modules=modules,
    )


def summarize(data):
    stages = data["modules"]
    inputs = {name for name, row in stages.items() if row["stage"] == "input"}
    exercised = {
        k
        for k in inputs
        if stages[k]["package"] and stages[k]["evidence"] != "unverified"
    }
    return dict(
        inputStages=len(inputs),
        supportStages=len(stages) - len(inputs),
        partial=sorted(exercised),
        withoutInventoryEvidence=len(inputs - exercised),
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--generate", action="store_true", help="emit JSON to stdout")
    group.add_argument(
        "--verify", action="store_true", help="rebuild from pinned wheel and compare"
    )
    args = parser.parse_args()
    if args.generate:
        print(json.dumps(inventory(), indent=2))
    else:
        data = json.loads(BASELINE.read_bytes())
        if args.verify and inventory() != data:
            raise SystemExit("inventory drift, review before updating the comparison")
        print(json.dumps(summarize(data), indent=2))
