"""Run the published pre-commit recipe with its real toolchain in a fresh checkout."""
import json
import shutil
import tempfile
from pathlib import Path
from rehearse import PACKAGE, invoke, write


def trial(root):
    shutil.copytree(PACKAGE, root / "packages/capability-coverage")
    (root/".seikika").mkdir()
    for path, body in [("clean.py","print('ok')"), ("dirty.py","import os"), ("ignored.py","import sys")]:
        (root/path).write_text(body+"\n")
    (root/"ruff.toml").write_text('extend-exclude = ["ignored.py"]\n')
    (root/".gitignore").write_text(".coverage-ci/\n")
    (root/".pre-commit-config.yaml").write_text("""repos:
  - repo: local
    hooks:
      - id: python-lint
        name: Python lint with execution evidence
        language: system
        entry: python3 packages/capability-coverage/ruff_receipt.py --team api --capability lint --provider pre-commit --scope explicit --out .coverage-ci --
        types: [python]
        files: ^(clean|dirty|ignored)\\.py$
""")
    write(root/".seikika/capabilities.json",{"format":"seikika-capabilities/v1","requirements":[
        {"team":"api","capability":"lint","files":["*.py"]}]})
    for args in (["init","-q"],["add","."],["-c","user.name=Fixture","-c","user.email=fixture@example.invalid","commit","-qm","fixture"]):
        invoke(root,"git",*args)
    def run(files,hook_exit,expected,missing):
        output=root/".coverage-ci"
        if output.exists():
            shutil.rmtree(output)
        invoke(root,"pre-commit","run","python-lint",*files,expected=hook_exit)
        evidence=[v for path in sorted(output.glob("ruff-*.json")) for v in ("--evidence",str(path))]
        assert evidence
        doc=json.loads(invoke(root,"seikika","tools","coverage","runs",*evidence,"--format","json","--fail-on-gap",expected=1))
        row=doc["requirements"][0]
        assert (row["evaluated"],row["expected"],row["missing"])==(expected,3,missing)
        return doc
    doc=run(["--all-files"],1,2,["ignored.py"])
    assert any(r["subjects"].get("dirty.py",{}).get("rules")==["F401"] for r in doc["runs"].values())
    run(["--files","clean.py"],0,1,["dirty.py","ignored.py"])
    print("Native hook preserved F401, engine exclusion and patch omission (2/3 then 1/3).")


if __name__=="__main__":
    with tempfile.TemporaryDirectory() as directory:
        trial(Path(directory))
