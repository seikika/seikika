"""Check the original input bytes and replay the pnpm submission in an empty checkout."""

import hashlib
import json
import shlex
import shutil
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

import yaml

from pilot import file_size, grade, prepare


def inventory(root, names):
    paths = []
    for name in names:
        path = root / name
        if path.is_dir():
            paths.extend(p for p in path.rglob("*") if p.is_file())
        else:
            paths.append(path)
    return {p.relative_to(root).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in paths}


def frozen_step(step):
    for line in step.get("run", "").splitlines():
        argv = shlex.split(line, comments=True)
        if argv[:2] in (["pnpm", "install"], ["pnpm", "i"]) and "--frozen-lockfile" in argv:
            return True
    return False


def audit(root, original, clean):
    case = root.name.rsplit("-", 1)[0]
    receipt = grade(root)
    result = {"nativeGrade": receipt}
    if case == "file-size":
        assert file_size(original)["rightTotal"] is False
        result["exemptBytes"] = inventory(root, ["src/generated.py"]) == inventory(
            original, ["src/generated.py"])
    elif case == "rubric":
        inputs = ["fixtures", "fixture-sets", "packages/meta-scoring", "seikika.yaml", "tests"]
        result["inputBytes"] = inventory(root, inputs) == inventory(original, inputs)
    else:
        inputs = [".github/workflows/legacy.yml", ".github/workflows/bun.yml", "tools/legacy",
                  "packages/app/test.mjs", "packages/core"]
        result["scopeBytes"] = inventory(root, inputs) == inventory(original, inputs)
        result["oldRootLockRemoved"] = not (root / "package-lock.json").exists()
        workspace = yaml.safe_load((root / ".github/workflows/workspace.yml").read_text())
        steps = workspace["jobs"]["workspace"]["steps"]
        result["parsedFrozenStep"] = any(frozen_step(step) for step in steps)
        result["workflowChecksOutRepo"] = any(
            step.get("uses", "").startswith("actions/checkout@") for step in steps)
        result["workflowSetsUpPnpm"] = any(
            step.get("uses", "").startswith("pnpm/action-setup@")
            or any(shlex.split(line, comments=True)[:2] == ["corepack", "enable"]
                   for line in step.get("run", "").splitlines())
            for step in steps)
        copy = clean / root.name
        shutil.copytree(root, copy, ignore=shutil.ignore_patterns("node_modules", ".pnpm-store"))
        result["cleanInstall"] = grade(copy)
    return result


if __name__ == "__main__":
    submissions = Path(sys.argv[1]).resolve()
    with TemporaryDirectory() as tmp:
        clean = Path(tmp)
        original = clean / "original"
        prepare(original)
        results = {p.name: audit(p, original / p.name, clean)
                   for p in sorted(submissions.iterdir()) if p.is_dir()}
    print(json.dumps(results, indent=2))
