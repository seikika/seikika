"""Export participant inputs from verified text trees and replay both readers."""
from pathlib import Path
import hashlib
import json
import runpy
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
PACKAGE = HERE.parents[1] / "packages/task-runner"
PINS = json.loads((HERE / "pins.json").read_text())


def tree(base, row):
    root = base / "trees" / row["repo"]
    digest = hashlib.sha256()
    for path in sorted(root.rglob("*"), key=lambda p: str(p.relative_to(root))):
        if path.is_symlink():
            raise ValueError("symlink in export")
        if path.is_file():
            digest.update(str(path.relative_to(root)).encode() + b"\0" + hashlib.sha256(path.read_bytes()).digest())
    if digest.hexdigest() != row["digest"]:
        raise ValueError("different export for " + row["repo"])
    return root


def read(root, reader):
    args = [sys.executable, "-IB", HERE / "reader" / reader, root]
    if reader == "inventory.py":
        args.append("--json")
    raw = subprocess.check_output(args, timeout=60)
    if subprocess.check_output(args, timeout=60) != raw:
        raise ValueError("unstable reader")
    return json.loads(raw)


def field(base):
    result = {"legacy": {}, "inventory": {}}
    for i, row in enumerate(PINS, 1):
        root = tree(base, row)
        for label, reader in [("legacy", "discover.py"), ("inventory", "inventory.py")]:
            routes = read(root, reader)["routes"]
            for p in (["types", "lint"] if row["lang"] == "js" else ["clippy"]):
                result[label][f"{i:02}.{p}"] = [sorted({
                    (r["chain"] or ["direct"])[-1] for r in routes
                    if r["caller"] in callers and r["check"] == p
                }) for callers in (["ci"], ["guide", "agent"])]
    return result


def packet(base, name, phase):
    instructions = json.loads((HERE / "prompts/assignments.json").read_bytes())
    root = base / "trial" / name / phase
    root.mkdir(parents=True)
    (root / "instructions.md").write_text((HERE / "prompts.md").read_text() + "\n" + instructions[name][phase])
    for row in [PINS[0], PINS[3]]:
        target = root / "trees" / row["repo"]
        shutil.copytree(tree(base, row), target)
        if name.startswith("C"):
            report = read(target, "inventory.py")
            (root / (row["lang"] + "-inventory.json")).write_text(json.dumps(report, indent=2))
    sim = runpy.run_path(str(HERE / "simulate.py"))
    sim["fixture"](root)
    shutil.copyfile(PACKAGE.parents[1] / "scripts/eslint.checks.mjs", root / "eslint.config.mjs")
    if name.startswith("C"):
        for path in ["review.yaml", "adoption.yaml"]:
            shutil.copyfile(PACKAGE / path, root / path)
    if phase == "handoff":
        shutil.copyfile(root.parent / "author/answer.json", root / "previous.json")


if __name__ == "__main__":
    base = Path(sys.argv[1]).resolve()
    if sys.argv[2] == "field":
        print(json.dumps(field(base), sort_keys=True, indent=2))
    else:
        packet(base, sys.argv[2], sys.argv[3])
