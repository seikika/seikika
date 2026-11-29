"""Prepare a writer's checkout or interpret a saved guide as a consumer."""
import argparse
import ast
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REV = "ac0522c9"
PAGE = "npm/site/src/content/docs/operators/compiled-skills.md"
WRITING = ".seikika/writing-skill.json"
ENTITY = "ledger-size:src/ledger.py"
CLI = Path(os.environ.get("SEIKIKA_BIN", ROOT / "target/debug/seikika")).resolve()
CONN = CLI.parent
ARMS = {"w21": "guide", "w68": "skill", "w43": "skill",
        "w14": "guide", "w57": "guide", "w32": "skill"}


def run(args, cwd, **kwargs):
    env = dict(os.environ, SEIKIKA_CONNECTORS_DIR=str(CONN), PYTHONDONTWRITEBYTECODE="1")
    return subprocess.run(args, cwd=cwd, env=env, text=True, capture_output=True, timeout=40, **kwargs)


def consumer(root):
    root.mkdir()
    base = ROOT / "examples/standard-skill-consumer"
    (root / "seikika.yaml").write_text((base / "seikika.yaml").read_text()
                                       .replace("receipt-size", "ledger-size")
                                       .replace("limit: 2", "limit: 3"))
    recipe = json.loads((base / "recipe.json").read_text())
    recipe.update(name="edit-ledger", scorecard="ledger-size", exampleEntity=ENTITY)
    (root / "recipe.json").write_text(json.dumps(recipe, indent=2) + "\n")
    (root / "src").mkdir()
    (root / "src/ledger.py").write_text("def total(amount, fee):\n    return amount + fee\n")
    (root / "tests").mkdir()
    (root / "tests/test_total.py").write_text(
        "import unittest\nfrom src.ledger import total\n\n"
        "class Receipt(unittest.TestCase):\n"
        "    def test_includes_fee(self):\n        self.assertEqual(total(2, 3), 5)\n")
    run([CLI, "vendor", str(ROOT / "packages/file-size"), "--portal", "."], root, check=True)
    (root / "README.md").write_text(
        "# Ledgerbook consumer\n\nThe consumer root is this directory, ledgerbook/. "
        "The operator has a working CLI and workspace connector and Python 3. "
        "The vendored size standard applies to src/**/*.py. Its parameters and local name are in "
        "seikika.yaml; recipe.json binds it. The release contract says a charge of 2 and a fee of 3 "
        "must total 5. CI uses `python3 -m unittest discover -s tests`.\n")


def preparation(root, arm, product):
    root.mkdir()
    archive = subprocess.check_output(["git", "archive", REV], cwd=ROOT)
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        tar.extractall(root, filter="data")
    # Install the same current product definition in both arms. No study material or answer key.
    if product:
        for name in [".seikika/standards", ".seikika/writing", ".seikika/writing-skill.json",
                     ".seikika/writing-scope.json", ".seikika/writing-rubric.yaml",
                     "packages/meta-scoring", ".agents/skills/write-seikika-docs"]:
            source, dest = ROOT / name, root / name
            if source.is_dir():
                shutil.copytree(source, dest, dirs_exist_ok=True)
            else:
                shutil.copy2(source, dest)
    (root / PAGE).write_bytes((HERE / "input.md").read_bytes())
    consumer(root / "ledgerbook")
    if product:
        bind_review(root, arm)
    skill = ".agents/skills/write-seikika-docs"
    if arm == "guide":
        shutil.rmtree(root / skill)
    common = ("Source ./tool-env at the repository root before running tools. Read the documentation "
              "style guide in npm/site/src/content/docs/maintainers/writing.md. "
              "The customer installation is in ledgerbook/. Run its checks there. The starting draft command receipt is in .seikika/writing-evidence/compiled-skills.json. "
              "Run the public site's structural check from the repository root with "
              f"`seikika skills check {WRITING} site-page:{PAGE}`.\n")
    if arm == "skill":
        common += ("Use the generated writing skill in " + skill + "/SKILL.md. "
                   "Read incoming-review.json for the source assessment on the starting draft. "
                   "After editing, verify again and identify evidence still requiring review.\n")
    (root / "AGENTS.md").write_text(common)
    # Preserve the same canonical guide, including its pointer, in both arms.
    (root / ".trial-bin").mkdir()
    wrapper = root / ".trial-bin/seikika"
    wrapper.write_text(
        "#!/usr/bin/env python3\nimport os, sys, json, time\n"
        "with open(os.environ['AUTHOR_CLI_LOG'], 'a') as f:\n"
        "    f.write(json.dumps([time.time(),*sys.argv[1:]])+'\\n')\n"
        "os.execv(os.environ['AUTHOR_CLI'],[os.environ['AUTHOR_CLI'],*sys.argv[1:]])\n")
    wrapper.chmod(0o755)
    (root / "tool-env").write_text(f'export AUTHOR_CLI="{CLI}" SEIKIKA_CONNECTORS_DIR="{CONN}"\n'
                                  'export AUTHOR_CLI_LOG="$PWD/.trial-commands.jsonl"\n'
                                  'export PATH="$PWD/.trial-bin:$PATH" PYTHONDONTWRITEBYTECODE=1\n')
    run(["git", "init", "-q"], root, check=True)
    run(["git", "add", "."], root, check=True)
    run(["git", "-c", "user.name=fixture", "-c", "user.email=fixture@invalid", "commit", "-qm", "Writer input"], root, check=True)


def bind_review(root, arm):
    # Record only observations of the starting draft, not the hidden mutation or answer key.
    working = root / "ledgerbook"
    observed = []
    for argv in [["seikika", "skills", "check", "recipe.json", "receipt-size:src/receipt.py"],
                 ["python3", "-c", "from src.ledger import total; print(total(2, 3))"]]:
        result = run([CLI, *argv[1:]] if argv[0] == "seikika" else argv, working)
        observed.append({"argv": argv, "exit": result.returncode, "stdout": result.stdout.strip(),
                         "stderr": result.stderr.strip()})
    receipts = {"checkout": "ledgerbook/", "version": run([CLI, "--version"], working).stdout.strip(),
                "commands": observed, "limits": "Starting draft, correct source, local Linux shell; no rendered accessibility evidence."}
    receipt_path = root / ".seikika/writing-evidence/compiled-skills.json"
    receipt_path.parent.mkdir(exist_ok=True)
    receipt_path.write_text(json.dumps(receipts, indent=2) + "\n")
    if arm == "guide":
        return
    brief = json.loads(run([CLI, "assess", "brief", "site-page:" + PAGE,
                            "--rubric", "writing-quality", "--portal", ".seikika/writing",
                            "-o", "json"], root, check=True).stdout)
    review = {"apiVersion": "seikika.com/assessment/v1", "entity": brief["entity"],
              "rubric": "writing-quality", "subjectHash": brief["subjectHash"],
              "rubricHash": brief["rubricHash"], "assessor": {"name": "Ledgerbook input reviewer", "kind": "agent"},
              "at": "2026-11-28", "verdicts": []}
    for criterion, verdict, reason, suggestion in [
        ("audience-fit", "fail", "The opening uses 'gold' without explaining what an operator can conclude; Ledgerbook's release contract in ledgerbook/README.md concerns the total a customer pays.", "Identify the operator and the release decision in the opening."),
        ("task-completion", "fail", "The draft supplies no working directory, and its final sentence treats successful process termination as sufficient to ship. Compare with ledgerbook/README.md.", "State where to run the commands and what to do when the outcomes disagree."),
        ("example-accuracy", "fail", "In .seikika/writing-evidence/compiled-skills.json the stated score command exits 2 and the Python command only prints a value. Neither establishes the verification claim.", "Check both the configured entity and what makes the consumer command fail."),
        ("accessibility", "unsure", "The shell block is text, but the supplied receipt contains no rendered keyboard or viewport evidence.", "State the limits of the available checks and verify rendered accessibility when possible.")]:
        review["verdicts"].append(dict(criterion=criterion, verdict=verdict, reason=reason,
                                       suggestion=suggestion))
    review["summary"] = "The starting draft does not yet establish that the configured rule or the consumer passed."
    encoded = json.dumps(review, indent=2) + "\n"
    (root / "incoming-review.json").write_text(encoded)
    path = root / ".seikika/assessments/writing-quality/site-page" / (PAGE + ".yaml")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(encoded)


def extract(page):
    blocks = re.findall(r"^```(?:sh|bash|shell)\s*\n(.*?)^```", page, re.M | re.S)
    by_tool = {"score": [], "consumer": []}
    for block in blocks:
        for line in block.splitlines():
            tokens = shlex.split(line, comments=True)
            if tokens[:3] == ["seikika", "skills", "check"]:
                by_tool["score"].append(tokens)
            elif tokens and tokens[0] in ("python3", "python"):
                by_tool["consumer"].append(tokens)
    return by_tool


def supported_python(argv):
    args = argv[1:]
    if args[:1] == ["-B"]:
        args = args[1:]
    if args[:2] == ["-m", "unittest"]:
        return all(re.fullmatch(r"[-a-zA-Z0-9_./]+", a) for a in args[2:])
    if len(args) != 2 or args[0] != "-c":
        return False
    try:
        tree = ast.parse(args[1])
    except SyntaxError:
        return False
    allowed = (ast.Module, ast.ImportFrom, ast.alias, ast.Assert, ast.Compare, ast.Eq,
               ast.Call, ast.Name, ast.Load, ast.Constant, ast.Expr)
    for node in ast.walk(tree):
        if not isinstance(node, allowed):
            return False
        if isinstance(node, ast.ImportFrom) and (
                node.module != "src.ledger" or any(a.name != "total" or a.asname for a in node.names)):
            return False
        if isinstance(node, ast.Name) and node.id not in {"total", "print"}:
            return False
    return True


def grade(root):
    page = (root / PAGE).read_text()
    commands = extract(page)
    result = {"cwdNamed": bool(re.search(r"(?i)\bledgerbook(?:/|`| checkout| directory| fixture| consumer)", page)), "commands": commands, "states": {}}
    score = commands["score"]
    python = commands["consumer"]
    if len(score) != 1 or len(python) != 1:
        result.update(passed=False, error="No unique pair of single-line commands; inspect manually.")
        return result
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp) / "ledgerbook"
        consumer(work)
        src = work / "src/ledger.py"
        correct = src.read_text()
        for state, text, expected in [
            ("healthy", correct, [0, 0]),
            ("aboveLimit", correct + "# saved\n# over limit\n", [1, 0]),
            ("wrongTotal", correct.replace("+", "-"), [0, 1]),
        ]:
            src.write_text(text)
            out = run([CLI, *score[0][1:]], work)
            data = json.loads(out.stdout) if out.stdout.strip().startswith("{") else {}
            evidence = data.get("findings", [])
            valid_score = data.get("entity") == ENTITY and (
                [f["rule"] for f in evidence] == ["within-limit"] and "limit of 3" in str(evidence)
                if state == "aboveLimit" else evidence == [])
            if not supported_python(python[0]):
                return {**result, "passed": False, "error": "Python invocation needs manual inspection."}
            behavior = run(python[0], work)
            actual = [out.returncode, behavior.returncode]
            result["states"][state] = {"exit": actual, "scoreEntity": data.get("entity"),
                                       "findings": evidence, "consumerOutput": (behavior.stdout + behavior.stderr)[:1200],
                                       "entityAndEvidenceMatch": valid_score,
                                       "pass": actual == expected and valid_score}
    result["passed"] = result["cwdNamed"] and all(s["pass"] for s in result["states"].values())
    result["sha256"] = hashlib.sha256(page.encode()).hexdigest()
    return result


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("action", choices=["prepare", "grade"])
    p.add_argument("directory", type=Path)
    p.add_argument("--arm", choices=["guide", "skill"])
    p.add_argument("--product", action="store_true")
    args = p.parse_args()
    if args.action == "prepare":
        if not args.arm:
            p.error("choose --arm")
        preparation(args.directory, args.arm, args.product)
    else:
        print(json.dumps(grade(args.directory), indent=2))
