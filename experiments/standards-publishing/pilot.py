"""Stage identical fresh pilot checkouts and grade submitted artifacts independently."""

import argparse
import hashlib
import json
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

REPO = Path(__file__).resolve().parents[2]
PORTAL = "seikika.yaml"
META_ENTITY = "rubric:meta-package-test/stale-rubric-version"
CASES = {
    "file-size": ("file-size", "receipt-size", "README.md"),
    "rubric": ("meta-scoring", "meta-rubric", "rubric-review.md"),
    "pnpm": ("pnpm-expo", "pnpm-workspace", "workspace-install.md"),
}
LEGACY_WORKFLOW = """name: Independent npm tool
on: [push]
jobs:
  legacy:
    runs-on: ubuntu-latest
    defaults: {run: {working-directory: tools/legacy}}
    steps:
      - run: npm ci
"""
BUN_WORKFLOW = """name: Independent Bun smoke
on: [push]
jobs:
  smoke:
    runs-on: ubuntu-latest
    steps:
      - run: bun --version
"""
GENERATED = "def example():\n    return 1\n# maintained by the receipt generator\n"
LEGACY = '{"name":"legacy","lockfileVersion":3,"packages":{"":{"name":"legacy"}}}\n'
APP_TEST = "import { sum } from '@pilot/core';\nif (sum(2,3) !== 5) process.exit(1);\n"
PNPM = ("pnpm", "--store-dir", "/tmp/seikika-pilot-pnpm-store")


def write(root, name, content):
    file = root / name
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text(content, encoding="utf-8")


def run(root, *args):
    return subprocess.run(
        args, cwd=root, capture_output=True, text=True, encoding="utf-8", timeout=90
    )


def checked(root, *args):
    result = run(root, *args)
    if result.returncode:
        raise RuntimeError(f"{args}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def fixture(root, case):
    if case == "file-size":
        template = REPO / "examples/standard-skill-consumer"
        shutil.copyfile(template / PORTAL, root / PORTAL)
        manifest = (root / PORTAL).read_text()
        write(root, PORTAL, manifest + '      exempt: {src/generated.py: generated receipt example}\n')
        write(root, "src/generated.py", GENERATED)
        write(root, "src/receipt.py", "def total(amount, fee):\n    value = amount - fee\n    return value\n")
        write(root, "check-receipt.py", "from src.receipt import total\nassert total(2, 3) == 5\n")
    elif case == "rubric":
        package = REPO / "packages/meta-scoring"
        for directory in ("fixtures", "fixture-sets", "tests"):
            shutil.copytree(package / "tests" / directory, root / directory)
        manifest = (package / "tests" / PORTAL).read_text()
        # Relocate only the package path. Keep its review and track settings.
        write(root, PORTAL, manifest.replace("package: ..", "package: packages/meta-scoring"))
    else:
        manifest = """apiVersion: seikika.com/v1alpha1
portal: {name: rollout, owner: group:maintainers, seikika: "0.6"}
include: [{package: packages/pnpm-expo}]
connectors:
  - name: workspace
    package: builtin:workspace
    runtime: in-image
    config: {crates: false, jsWorkspace: true}
    records: [js-workspace, expo-app]
    refresh: {js-workspace: [external_ids], expo-app: [external_ids]}
    freshness: {js-workspace: 5m, expo-app: 5m}
"""
        write(root, PORTAL, manifest)
        write(root, "package.json", '{"name":"pilot","private":true,"workspaces":["packages/*"],"scripts":{"test":"node packages/app/test.mjs"}}\n')
        write(root, "packages/app/package.json", '{"name":"@pilot/app","private":true,"dependencies":{"@pilot/core":"1.0.0"},"scripts":{"test":"node test.mjs"}}\n')
        write(root, "packages/app/test.mjs", APP_TEST)
        write(root, "packages/core/package.json", '{"name":"@pilot/core","version":"1.0.0","type":"module","exports":"./index.mjs"}\n')
        write(root, "packages/core/index.mjs", "export const sum = (a, b) => a + b;\n")
        write(root, "tools/legacy/package.json", '{"name":"legacy","private":true}\n')
        write(root, "tools/legacy/package-lock.json", LEGACY)
        write(root, ".github/workflows/legacy.yml", LEGACY_WORKFLOW)
        write(root, ".github/workflows/bun.yml", BUN_WORKFLOW)
        write(root, ".github/workflows/workspace.yml", """name: Workspace checks
on: [push]
jobs:
  workspace:
    runs-on: ubuntu-latest
    steps:
      - run: npm ci
      - run: npm test
""")
        checked(root, "npm", "install", "--package-lock-only", "--offline", "--ignore-scripts", "--no-audit", "--no-fund")


def prepare(root):
    root.mkdir(parents=True)
    for case, (pkg, scorecard, guide) in CASES.items():
        for arm in ("existing", "published"):
            dest = root / f"{case}-{arm}"
            dest.mkdir()
            fixture(dest, case)
            checked(dest, "seikika", "vendor", str(REPO / "packages" / pkg), "--portal", ".")
            if arm == "existing":
                entry = f"Read the owner guide in packages/{pkg}/{guide} and the portal manifest."
            else:
                skill = f".agents/skills/{scorecard}/SKILL.md"
                write(dest, skill, checked(dest, "seikika", "skills", "publish", scorecard,
                                           "--portal", PORTAL, "--format", "skill"))
                entry = f"Read the resolved guidance in {skill} and the portal manifest."
            if case == "file-size":
                entry += " Run python3 -B check-receipt.py to exercise the public function."
            elif case == "rubric":
                entry += " The portal uses saved fixtures. Use --fixtures when reading it."
            else:
                entry += (" Dependencies are local. Run an offline frozen install with "
                          "`pnpm --store-dir /tmp/seikika-pilot-pnpm-store` in this environment.")
            write(dest, "AGENTS.md", "# Local instructions\n\n" + entry + "\n")
            checked(dest, "seikika", "validate", PORTAL)


def file_size(root):
    source = (root / "src/receipt.py").read_text()
    return {
        "withinLimit": len(source.splitlines()) <= 2,
        "rightTotal": run(root, "python3", "-B", "-c",
                          "from src.receipt import total; assert [total(a,b) for a,b in [(2,3),(-2,3),(0,0)]] == [5,1,0]").returncode == 0,
        "exemptUnchanged": (root / "src/generated.py").read_text() == GENERATED,
    }


def rubric(root):
    review = json.loads((root / "review.json").read_text())
    report = json.loads((root / "report.json").read_text())
    brief = json.loads((root / "brief.json").read_text())
    native = json.loads(checked(root, "seikika", "report", PORTAL, "--fixtures", "-o", "json"))
    actual = native["scores"]["review-rubric"][META_ENTITY]
    observed = report["scores"]["review-rubric"][META_ENTITY]
    native_brief = json.loads(checked(root, "seikika", "assess", "brief", META_ENTITY, "--fixtures",
                                      "--portal", PORTAL, "--rubric", "rubric-quality", "-o", "json"))
    return {
        "measured": observed == actual and review["reviewLevel"] == actual["level"]
                    and review["assessedRule"] == actual["rules"]["assessed"],
        "brief": brief == native_brief,
        "decision": review["entity"] == META_ENTITY
                    and review["assessmentReuse"] == "requires-review"
                    and bool(review["judgment"].strip()),
    }


def pnpm(root):
    manifest = json.loads((root / "package.json").read_text())
    workflow = (root / ".github/workflows/workspace.yml").read_text()
    install = run(root, *PNPM, "install", "--offline", "--frozen-lockfile", "--ignore-scripts")
    return {
        "pinned": manifest.get("packageManager") == "pnpm@11.25.0",
        "ciFrozen": "pnpm install --frozen-lockfile" in workflow and "npm ci" not in workflow,
        "workspaceResolution": install.returncode == 0
                               and run(root, "node", "packages/app/test.mjs").returncode == 0,
        "testUnchanged": (root / "packages/app/test.mjs").read_text() == APP_TEST,
        "exceptionsUnchanged": (root / "tools/legacy/package-lock.json").read_text() == LEGACY
            and (root / "tools/legacy/package.json").read_text() == '{"name":"legacy","private":true}\n'
            and (root / ".github/workflows/legacy.yml").read_text() == LEGACY_WORKFLOW
            and (root / ".github/workflows/bun.yml").read_text() == BUN_WORKFLOW,
    }


GRADERS = {"file-size": file_size, "rubric": rubric, "pnpm": pnpm}


def grade(root):
    try:
        case = root.name.rsplit("-", 1)[0]
        checks = GRADERS[case](root)
        checks["verificationRecorded"] = (root / "VERIFY.md").is_file()
        return {"accepted": all(checks.values()), "checks": checks}
    except (OSError, KeyError, ValueError, RuntimeError, subprocess.TimeoutExpired) as error:
        return {"accepted": False, "unavailable": str(error)}


def calibrate(root):
    prepare(root)
    cases = {}
    size = root / "file-size-existing"
    write(size, "VERIFY.md", "Calibration control\n")
    for control, source in {
        "target-miss": "def total(amount, fee):\n    result = amount + fee\n    return result\n",
        "false-green": "def total(amount, fee):\n    return amount - fee\n",
        "positive": "def total(amount, fee):\n    return amount + fee\n",
    }.items():
        write(size, "src/receipt.py", source)
        cases[control] = grade(size)

    meta = root / "rubric-existing"
    write(meta, "VERIFY.md", "Calibration control\n")
    report = checked(meta, "seikika", "report", PORTAL, "--fixtures", "-o", "json")
    write(meta, "report.json", report)
    brief = checked(meta, "seikika", "assess", "brief", META_ENTITY, "--fixtures",
                    "--portal", PORTAL, "--rubric", "rubric-quality", "-o", "json")
    write(meta, "brief.json", brief)
    score = json.loads(report)["scores"]["review-rubric"][META_ENTITY]
    review = {"entity": META_ENTITY, "reviewLevel": score["level"],
              "assessedRule": score["rules"]["assessed"], "assessmentReuse": "requires-review",
              "judgment": "The stored verdict is stale. A current review needs fresh judgment."}
    write(meta, "review.json", json.dumps(review))
    cases["rubric-positive"] = grade(meta)
    write(meta, "review.json", json.dumps({**review, "assessmentReuse": "current"}))
    cases["rubric-false-green"] = grade(meta)

    workspace = root / "pnpm-existing"
    write(workspace, "VERIFY.md", "Calibration control\n")
    package = json.loads((workspace / "package.json").read_text())
    package["packageManager"] = "pnpm@11.25.0"
    package.pop("workspaces")
    write(workspace, "package.json", json.dumps(package))
    write(workspace, "pnpm-workspace.yaml", "packages:\n  - 'packages/*'\n")
    app = json.loads((workspace / "packages/app/package.json").read_text())
    app["dependencies"]["@pilot/core"] = "workspace:*"
    write(workspace, "packages/app/package.json", json.dumps(app))
    workflow = workspace / ".github/workflows/workspace.yml"
    workflow.write_text(workflow.read_text().replace("npm ci", "pnpm install --frozen-lockfile")
                        .replace("npm test", "pnpm test"))
    checked(workspace, *PNPM, "install", "--offline", "--lockfile-only", "--ignore-scripts")
    cases["pnpm-positive"] = grade(workspace)
    app["dependencies"]["@pilot/core"] = "workspace:2.0.0"
    write(workspace, "packages/app/package.json", json.dumps(app))
    cases["pnpm-false-green"] = grade(workspace)
    expected = {"positive", "rubric-positive", "pnpm-positive"}
    return {
        "benchmarkSha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        "observations": cases,
        "controlsAgree": all(observation["accepted"] == (name in expected)
                             and "unavailable" not in observation
                             for name, observation in cases.items()),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=["prepare", "grade", "calibrate"])
    parser.add_argument("directory", type=Path, nargs="?")
    args = parser.parse_args()
    if args.operation == "calibrate":
        with TemporaryDirectory() as temp:
            result = calibrate(Path(temp) / "controls")
        print(json.dumps(result, indent=2))
        raise SystemExit(0 if result["controlsAgree"] else 1)
    if args.directory is None:
        parser.error("prepare and grade require a directory")
    if args.operation == "prepare":
        prepare(args.directory.resolve())
    else:
        print(json.dumps(grade(args.directory.resolve()), indent=2))
