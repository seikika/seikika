"""Exercise the installed CLI and a vendored package from a clean Git consumer."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

from jsonschema import Draft202012Validator

HERE = Path(__file__).resolve().parent
PACKAGE = HERE.parents[1] / "packages" / "capability-coverage"


def invoke(root, *argv, expected=0):
    result = subprocess.run(argv, cwd=root, capture_output=True, text=True, check=False)
    if result.returncode != expected:
        raise AssertionError((argv, result.returncode, result.stdout, result.stderr))
    return result.stdout


def write(path, data):
    path.write_text(json.dumps(data, indent=2) + "\n")


def artifact(root, name):
    return {"path": name, "sha256": hashlib.sha256((root / name).read_bytes()).hexdigest()}


def outcomes(*paths):
    return {"kind": "outcomes", "subjects": [{"path": p, "state": "evaluated"} for p in paths]}


def run(team, provider, engine, source, capability="lint", version="fixture"):
    return dict(id=f"{team}-{engine}", team=team, capability=capability, provider=provider,
                engine=engine, engineVersion=version, providerVersion="fixture",
                scope="full", status="completed", source=source)


def rehearse(root):
    root.mkdir(parents=True, exist_ok=True)
    if any(root.iterdir()):
        raise ValueError("the rehearsal needs an empty directory")
    shutil.copytree(PACKAGE, root / "vendor" / "coverage")
    shutil.copytree(HERE / "fixtures", root / "ci")
    portal = root / ".seikika"
    portal.mkdir()
    for name, text in {"clean.py": 'print("clean")\n', "dirty.py": "import os\n",
                       "a.ts": "export {};\n", "lib.rs": "pub fn ok() {}\n"}.items():
        (root / name).write_text(text)
    teams = {"api": ["*.py"], "infra": ["*.py"], "web": ["*.ts"], "ops": ["*.py"],
             "custom": ["*.py"], "sdk": ["*.rs"]}
    policy = {"format": "seikika-capabilities/v1", "requirements": [
        dict(team=t, capability="format" if t == "sdk" else "lint", files=f)
        for t, f in teams.items()]}
    write(portal / "capabilities.json", policy)
    (portal / "seikika.yaml").write_text("""apiVersion: seikika.com/v1alpha1
portal: {name: teams, title: Team coverage, owner: 'group:maintainers', seikika: '0.1'}
include:
  - package: ../vendor/coverage
    with:
      evidenceCommand: [seikika, tools, coverage, runs, --evidence, ci/bundle.json, --format, ndjson]
""")
    for args in (["init", "-q"], ["add", "."], ["-c", "user.name=Fixture",
                 "-c", "user.email=fixture@example.invalid", "commit", "-qm", "fixture"]):
        invoke(root, "git", *args)
    rev = invoke(root, "git", "rev-parse", "HEAD").strip()
    ci = root / "ci"
    def qlty(stem):
        return {"kind": "qlty", "sarif": artifact(ci, stem + ".sarif"),
                "traces": [artifact(ci, stem + ".yaml")], "verifiedFiles": ["clean.py"]}
    invoke(root, "rustfmt", "--check", "lib.rs")
    rustfmt = invoke(root, "rustfmt", "--version").strip()
    runs = [
        run("api", "qlty", "ruff", qlty("full"), version="0.14.6"),
        run("infra", "megalinter", "ruff", {"kind":"megalinter","descriptor":"PYTHON_RUFF",
            "workspace":"/project","report":artifact(ci,"mega.json")}),
        run("web","trunk","eslint", outcomes("a.ts")),
        run("ops","super-linter","ruff", outcomes("clean.py","dirty.py")),
        run("custom","bespoke","names", outcomes("clean.py")),
        run("custom","bespoke","imports", outcomes("clean.py","dirty.py")),
        run("custom","bespoke","headers", outcomes("dirty.py")),
        run("sdk","direct","rustfmt", outcomes("lib.rs"), capability="format", version=rustfmt)]
    runs[0]["providerVersion"] = "0.676.0"
    bundle = dict(format="seikika-check-runs/v1",revision=rev,runs=runs)
    def coverage(expected=0):
        write(ci / "bundle.json", bundle)
        return json.loads(invoke(root,"seikika","tools","coverage","runs","--evidence",
            "ci/bundle.json","--format","json","--fail-on-gap",expected=expected))
    def rows(doc):
        return {r["team"]: (r["evaluated"],r["expected"]) for r in doc["requirements"]}
    schema=json.loads((PACKAGE / "coverage.schema.json").read_text())
    Draft202012Validator.check_schema(schema)
    validator=Draft202012Validator(schema)
    validator.validate(policy)
    validator.validate(bundle)
    full = coverage()
    validator.validate(full)
    assert rows(full) == {t:(n,n) for t,n in dict(api=2,infra=2,web=1,ops=2,custom=2,sdk=1).items()}
    api = full["runs"]["api-ruff"]["subjects"]
    assert api["dirty.py"] == {"state":"findings","rules":["ruff:F401"]}
    assert api["clean.py"]["state"] == "evaluated"
    write(root / "full.json",full)
    runs[0]["source"] = qlty("patch")
    runs[0]["scope"] = "patch"
    partial = coverage(1)
    validator.validate(partial)
    assert rows(partial)["api"] == (1,2)
    assert partial["requirements"][0]["missing"] == ["dirty.py"]
    write(root / "partial.json",partial)
    invoke(root, "seikika","report",".seikika","-o","json","--out","scores.json")
    scores = json.loads((root / "scores.json").read_text())["scores"]["capability-coverage"]
    assert len(scores)==6 and scores["coverage:api/lint"]["rules"]["evaluated"]=="fail"
    assert scores["coverage:custom/lint"]["rules"]["evaluated"]=="pass"
    assert "Missing evaluation dirty.py" in scores["coverage:api/lint"]["evidence"]["evaluated"]
    invoke(root,"seikika","report",".seikika","-o","web","--out","web")
    html = (root / "web" / "index.html").read_text()
    for label in ["qlty / ruff (1)", "trunk / eslint (1)", "bespoke / imports (2)", "direct / rustfmt (1)"]:
        assert label in html, label
    runs[0] = run("api","pre-commit","ruff",outcomes("dirty.py","clean.py"))
    assert rows(coverage()) == rows(full)
    runs.pop(0)
    assert rows(coverage(1))["api"] == (0,2)
    runs.insert(0,run("api","qlty","ruff",qlty("full"),version="0.14.6"))
    runs[0]["providerVersion"]="0.676.0"
    del runs[0]["source"]["verifiedFiles"]
    targeted=coverage(1)
    assert rows(targeted)["api"]==(1,2)
    assert targeted["runs"]["api-ruff"]["subjects"]["clean.py"]=={"state":"targeted"}
    for field, value in [("engineVersion", "wrong"), ("providerVersion", "wrong")]:
        old = runs[0][field]
        runs[0][field] = value
        write(ci / "bundle.json", bundle)
        invoke(root, "seikika", "tools", "coverage", "runs", "--evidence", "ci/bundle.json", expected=2)
        runs[0][field] = old
    for traces in [[], [artifact(ci, "patch.yaml")], [artifact(ci,"full.yaml")] * 2]:
        runs[0]["source"]["traces"] = traces
        write(ci / "bundle.json", bundle)
        invoke(root, "seikika", "tools", "coverage", "runs", "--evidence", "ci/bundle.json", expected=2)
    runs[0].update(source=qlty("patch"),scope="patch")
    write(ci / "bundle.json", bundle)
    print("6 teams, 8 producer runs; full, patch, replacement, missing and target-only checks passed.")


if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out",type=Path,help="retain checkout, JSON reports and web/index.html")
    args=parser.parse_args()
    if args.out:
        rehearse(args.out.resolve())
    else:
        with tempfile.TemporaryDirectory() as directory:
            rehearse(Path(directory))
