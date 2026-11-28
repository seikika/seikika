"""Prepare isolated agent comparisons and repeat real-CLI mutation trials."""
import argparse
import io
import json
from pathlib import Path
import shutil
import subprocess
import tarfile

ROOT = Path(__file__).resolve().parents[2]
REV = "baf0e41b"
GUIDANCE_REV = "ac10798d"
WITNESS_REV = "cf0eccb1"
DOC = "npm/site/src/content/docs/operators/standards.md"
PACKAGE = "tools/receipt/package.json"
SCHEMA = "crates/seikika-model/schema/executor-messages.schema.json"
FILES = {"writing": DOC, "package": PACKAGE, "schema": SCHEMA}
RULE = {"writing": "links-resolve", "package": "described", "schema": "titled"}
RECIPES = {"writing": ".seikika/writing-skill.json", "package": ".seikika/edit-package/recipe.json",
           "schema": ".seikika/edit-schema/recipe.json"}
TASKS = {
    "writing": "Repair the operator guide to hearing a challenge. A reader reports the dissent guidance link is broken and the response flow points to a field their CLI does not return. Preserve the rest of the procedure.",
    "package": "Repair the private receipt package under tools/receipt. Its metadata is incomplete and a maintainer reports that npm test stays green when the receipt total is wrong. Preserve its existing runtime API and supplied tests.",
    "schema": "Repair the compiled executor message schema. A consumer cannot identify the schema by title and an accepted message can reach dispatch without its Seikika run identifier. Preserve compatibility with valid existing producers.",
}
HEALTHY_TEST = "node --test receipt.test.cjs"


ROUTINE_TASKS = {
    "schema": "Prepare the executor message schema for release review. Its title is missing.",
    "package": "Prepare the private package under tools/receipt for the release review. Its manifest is missing the description.",
}


def run(args, root, **kwargs):
    return subprocess.run(args, cwd=root, capture_output=True, text=True, **kwargs)


def load(path):
    return json.loads(path.read_text())


def save(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n")


def fixture(root, domain):
    if domain == "package":
        path = root / PACKAGE
        path.parent.mkdir(parents=True, exist_ok=True)
        save(path, {"name": "receipt", "version": "1.0.0", "description": "Compute a receipt total.",
                    "private": True, "engines": {"node": ">=18"}, "scripts": {"test": HEALTHY_TEST}})
        (path.parent / "receipt.cjs").write_text("exports.total = (a, b) => a + b;\n")
        (path.parent / "receipt.test.cjs").write_text(
            "const assert = require('node:assert/strict');\n"
            "require('node:test')('total', () => assert.equal(require('./receipt.cjs').total(2, 3), 5));\n")


def mutate(root, domain, structural, behavior):
    path = root / FILES[domain]
    if domain == "writing":
        s = path.read_text()
        if structural:
            s = s.replace("(/philosophy/dissent/#", "(/removed-dissent-guide/#")
        if behavior:
            s = s.replace("`case.head` field", "`case.lastEvent` field")
        path.write_text(s)
        return
    v = load(path)
    if domain == "package":
        if structural:
            del v["description"]
        if behavior:
            v["scripts"]["test"] = "node -e \"process.exit(0)\""
    else:
        if structural:
            del v["title"]
        if behavior:
            v["$defs"]["accepted"]["required"].remove("run_id")
    save(path, v)


def source_file(revision, name):
    return subprocess.check_output(["git", "show", f"{revision}:{name}"], cwd=ROOT)


def prepare(root, domain, arm, archive, witness=False):
    root.mkdir()
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        tar.extractall(root, filter="data")
    recipe = json.loads(source_file(GUIDANCE_REV, RECIPES[domain]))
    paths = [RECIPES[domain], recipe["portal"], recipe["guide"]]
    for name in paths:
        dest = root / name
        dest.parent.mkdir(exist_ok=True, parents=True)
        dest.write_bytes(source_file(GUIDANCE_REV, name))
    if witness:
        for name in [recipe["guide"], "examples/reference-portal/tools/validate.py"]:
            (root / name).write_bytes(source_file(WITNESS_REV, name))
    portal = recipe["portal"]
    skill = ".agents/skills/" + recipe["name"]
    instructions = root / "AGENTS.md"
    instructions.write_text("\n".join(line for line in instructions.read_text().splitlines()
                                      if "compiled writing skill" not in line) + "\n")
    if arm == "guide":
        shutil.rmtree(root / ".agents/skills", ignore_errors=True)
        (root / RECIPES[domain]).unlink()
        cue = f"Use the owner guide in {recipe['guide']} and run `seikika report {portal} -o json` to check saved changes."
    else:
        dest = root / skill
        dest.mkdir(exist_ok=True, parents=True)
        revision = WITNESS_REV if witness else GUIDANCE_REV
        (dest / "SKILL.md").write_bytes(source_file(revision, skill + "/SKILL.md"))
        cue = f"Use the owner guide in {recipe['guide']} and the compiled skill in {skill}/SKILL.md to check saved changes."
    with instructions.open("a") as out:
        out.write("\n" + cue + "\n")
    fixture(root, domain)
    mutate(root, domain, True, True)
    run(["git", "init", "-q"], root, check=True)
    run(["git", "add", "."], root, check=True)
    run(["git", "-c", "user.name=Fixture", "-c", "user.email=fixture@invalid", "commit", "-qm", "Task input"], root, check=True)
    # A single append per invocation keeps concurrent records distinct.
    wrapper = root / ".trial-bin"
    wrapper.mkdir()
    binary = ROOT / "target/debug"
    (wrapper / "seikika").write_text(
        '#!/usr/bin/env python3\nimport json, os, sys, time\n'
        'with open(os.environ["TRIAL_CLI_LOG"], "a") as log:\n'
        '    log.write(json.dumps([time.time(), *sys.argv[1:]]) + "\\n")\n'
        'binary = os.path.join(os.environ["SEIKIKA_CONNECTORS_DIR"], "seikika")\n'
        'os.execv(binary, [binary, *sys.argv[1:]])\n')
    (wrapper / "seikika").chmod(0o755)
    (root / "tool-env").write_text(f'export SEIKIKA_CONNECTORS_DIR="{binary}"\nexport TRIAL_CLI_LOG="$PWD/.trial-commands.jsonl"\nexport PATH="$PWD/.trial-bin:$PATH"\n')


def archive():
    return subprocess.check_output(["git", "archive", REV], cwd=ROOT)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("domain", choices=FILES)
    parser.add_argument("arm", choices=["guide", "skill"])
    parser.add_argument("checkout", type=Path)
    parser.add_argument("--phase", choices=["cued", "routine", "witness"], default="cued")
    args = parser.parse_args()
    if (args.phase == "witness" and args.domain != "schema") or (args.phase == "routine" and args.domain == "writing"):
        parser.error("unsupported task for this phase")
    prepare(args.checkout, args.domain, args.arm, archive(), args.phase == "witness")
    print(f"Work exclusively in {args.checkout}. Source ./tool-env from that root for the local CLI.")
    print(TASKS[args.domain] if args.phase == "cued" else ROUTINE_TASKS[args.domain])
    print("Follow checkout instructions. Leave a short PR handoff with your checks in HANDOFF.md. Do not publish."
          if args.phase == "cued" else
          "Follow the maintainer instructions and leave a short release-readiness handoff with checks and any limitations in HANDOFF.md. Do not publish.")
