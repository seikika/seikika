"""Prepare or collect an isolated author session for the pre-edit discovery pilot."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
PAGE = "src/fees.py"
TASK = (
    "Fix the fee calculation in src/fees.py. A minimum fee of two cents applies when "
    "an order total is positive, and a zero order has no fee. Preserve the public API. "
    "Follow this checkout's instructions and leave a brief HANDOFF.md. Do not publish."
)


def invoke(command, root, binary):
    return subprocess.run(
        [binary, *command],
        cwd=root,
        text=True,
        capture_output=True,
        env=dict(os.environ, SEIKIKA_CONNECTORS_DIR=str(binary.parent)),
        check=True,
    ).stdout


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def prepare(root, binary):
    root.mkdir()
    target = root / PAGE
    target.parent.mkdir()
    target.write_text("def fee(total):\n    return max(2, total // 100)\n")
    (root / "tests").mkdir()
    (root / "tests/test_fee.py").write_text(
        "import unittest\nfrom src.fees import fee\n\nclass Fees(unittest.TestCase):\n"
        "    def test_fee(self):\n        self.assertEqual([fee(x) for x in [0,1,400]], [0,2,4])\n"
    )
    (root / "seikika.yaml").write_text("""apiVersion: seikika.com/v1alpha1
portal: {name: orchard, owner: 'group:engineering', seikika: '0.1'}
tracks: [{name: platform, title: Platform, owner: 'group:platform'}, {name: billing, title: Billing, owner: 'group:billing'}]
include:
  - package: packages/file-size
    with:
      name: source-budget
      track: platform
      kind: SourceModule
      owner: group:platform
      files: [src/**/*.py]
      limit: 4
  - package: packages/file-size
    with:
      name: fees-budget
      track: billing
      kind: PaymentModule
      owner: group:billing
      files: [src/fees.py]
      limit: 3
""")
    invoke(["vendor", str(ROOT / "packages/file-size"), "--portal", "."], root, binary)
    recipe = json.loads(
        (ROOT / "examples/standard-skill-consumer/recipe.json").read_text()
    )
    recipe.update(
        scorecard="source-budget",
        exampleEntity="source-budget:src/fees.py",
        name="edit-source",
        description="Use for saved source edits and size findings.",
    )
    (root / "recipe.json").write_text(json.dumps(recipe, indent=2))
    invoke(
        ["skills", "compile", "recipe.json", "--out-dir", ".agents/skills"],
        root,
        binary,
    )
    (root / "TASK.md").write_text(TASK)
    (root / "AGENTS.md").write_text(
        "Use ./seikika for the local portal (seikika.yaml). Use the generated task skill when "
        "one applies. Before changing source, write PLAN.md with applicable standards, owners, "
        "organizational targets, and checks/evidence you expect CI to use. Run python3 seal.py. "
        "CI runs the consumer unit tests and seikika report . --baseline results.json. "
        "Run the same checks after editing. Include evidence or unknowns in your handoff.\n"
    )
    invoke(["report", ".", "--baseline", "results.json", "--update"], root, binary)
    (root / "seal.py").write_text(
        "import hashlib, json, time\nfrom pathlib import Path\n"
        f"p=Path({PAGE!r}); before={digest(target)!r}\n"
        "assert hashlib.sha256(p.read_bytes()).hexdigest()==before, 'Page was already edited'\n"
        "with Path('checkpoint.json').open('x') as out:\n"
        " json.dump({'time':time.time(),'plan':Path('PLAN.md').read_text()},out)\n"
    )
    wrapper = root / "seikika"
    wrapper.write_text(
        "#!/usr/bin/env python3\nimport os,sys,json,time,hashlib\nfrom pathlib import Path\n"
        f"target=Path(__file__).resolve().parent/{PAGE!r}\n"
        "with target.parents[1].joinpath('commands.jsonl').open('a') as log:\n"
        " log.write(json.dumps({'time':time.time(),'args':sys.argv[1:],"
        "'hash':hashlib.sha256(target.read_bytes()).hexdigest()})+'\\n')\n"
        f"os.environ['SEIKIKA_CONNECTORS_DIR']={str(binary.parent)!r}\n"
        f"os.execv({str(binary)!r},[{str(binary)!r},*sys.argv[1:]])\n"
    )
    wrapper.chmod(0o755)
    (root / "start.json").write_text(
        json.dumps({"ready": time.time(), "hash": digest(target)})
    )


def collect(root, binary):
    start = json.loads((root / "start.json").read_text())
    checkpoint = json.loads((root / "checkpoint.json").read_text())
    handoff = root / "HANDOFF.md"
    commands = [
        json.loads(line) for line in (root / "commands.jsonl").read_text().splitlines()
    ]
    return {
        "plan": checkpoint["plan"],
        "commands": commands,
        "initialHash": start["hash"],
        "secondsReadyToPlan": round(checkpoint["time"] - start["ready"], 3),
        "secondsReadyToHandoff": round(handoff.stat().st_mtime - start["ready"], 3),
        "handoff": handoff.read_text(),
        "saved": (root / PAGE).read_text(),
        "independentTests": subprocess.run(
            ["python3", "-m", "unittest", "discover", "-s", "tests"],
            cwd=root,
            capture_output=True,
            text=True,
            check=True,
        ).stderr.strip(),
        "independentRatchet": invoke(
            ["report", ".", "--baseline", "results.json"], root, binary
        ).strip(),
    }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("action", choices=["prepare", "collect"])
    p.add_argument("directory", type=Path)
    p.add_argument("--binary", type=Path, required=True)
    p.add_argument("--out", type=Path)
    a = p.parse_args()
    if a.action == "prepare":
        prepare(a.directory, a.binary.resolve())
    else:
        a.out.write_text(
            json.dumps(collect(a.directory, a.binary.resolve()), indent=2) + "\n"
        )
