"""Govern product standards, then check the built UI and English CLI fixtures."""
import argparse
from datetime import date
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CLI = os.environ.get("VERIFY", "seikika-verify")
UI = ROOT / "npm/report-ui/scripts"
PROBES = {
    "design": {"search": ["focus", "restore"], "layout": ["layout"], "provisional": ["provisional"]},
    "writing": {k: [k] for k in ("discovery", "partial", "preview", "refusal")},
    "review": {"agreement": ["agreement"]},
}


def execute(*args):
    return subprocess.check_output(args, cwd=ROOT)


def govern(out):
    spec = ROOT / "openclausespec"
    ref = runpy.run_path(str(spec / "reference.py"))
    policy = HERE.parent / "standards/behavior.yaml"
    if sha256(policy.read_bytes()).hexdigest() != policy.with_suffix(".sha256").read_text().strip():
        raise ValueError("unapproved behavior policy")
    rules = ref["load_clause"](policy.read_bytes())["require"]
    paths = [HERE / area / (name + ".yaml") for area, probes in PROBES.items()
             for names in probes.values() for name in names]
    if set(paths) != {p for p in HERE.rglob("*") if p.suffix in {".yaml", ".yml"}}:
        raise ValueError("review product scope")
    bundle = out / "clauses.json"
    pin = execute(CLI, "pack", *paths, "--out", bundle).decode().strip()
    execute(CLI, "install", bundle, "--sha256", pin, "--into", out / "installed")
    cases, expected = [], []
    for area, probes in PROBES.items():
        examples = ref["read_json"]((HERE / area / "vectors.json").read_bytes())
        if {k for k, _, _ in examples} != {n for names in probes.values() for n in names}:
            raise ValueError(f"{area} example inventory differs")
        for name, facts, verdict in examples:
            path = out / "installed" / (name + ".yaml")
            if not ref["valid_facts"](facts) or path.read_bytes() != (HERE / area / path.name).read_bytes():
                raise ValueError(f"invalid example or edition for {name}")
            contract = ref["load_clause"](path.read_bytes())["evidence"]
            cases.append(dict(clause=path.read_text(), facts=json.dumps(facts), evidence=contract))
            expected.append(verdict)
        for name in {k for k, _, _ in examples}:
            stats, missing = ref["examples"](out / "installed" / (name + ".yaml"), examples)
            if ref["decide"](rules, stats) != "pass":
                raise ValueError((name, stats, missing))
    batch = out / "cases.json"
    batch.write_text(json.dumps(cases))
    if json.loads(execute("node", spec / "independent/cli.mjs", batch)) != expected:
        raise ValueError("JavaScript reader disagreed")
    print(f"{len(paths)} installed definitions, {len(cases)} behavior examples, bundle {pin}")


def record(history, name, subject, receipt, report):
    history.append(dict(slug=name, subject=subject.name, receipt=receipt.name,
                        edition=report["clause"]["sha256"], date=date.today().isoformat()))


def capture(area, out, pages, history):
    if area == "design":
        subject = out / "report.html"
        tool = ["node", UI / "product.mjs"]
        subject.write_bytes(execute(*tool, "fixture"))
        execute("node", UI / "product-check.mjs")
    else:
        subject = out / "cli"
        tool = [sys.executable, "-B", HERE / "writing/measure.py"]
        execute(*tool, "capture", subject)
        execute(*tool, "test", subject)
    results = []
    for mode, names in PROBES[area].items():
        receipt = out / (mode + ".json")
        profiles = {ROOT / pages[name]["guide"]["contract"] for name in names}
        if len(profiles) != 1:
            raise ValueError(f"{mode} needs one shared evidence contract")
        profile = profiles.pop()
        execute(CLI, "measure", subject, "--profile", profile, "--save", receipt, "--", *tool, mode)
        for name in names:
            clause = out / "installed" / (name + ".yaml")
            proc = subprocess.run([CLI, "verify", clause, subject, receipt, "--profile", profile, "--json"],
                                  stdout=subprocess.PIPE, cwd=ROOT)
            if proc.returncode not in (0, 1, 2):
                raise ValueError("invalid verifier invocation")
            report = json.loads(proc.stdout)
            (out / (name + "-report.json")).write_bytes(proc.stdout)
            record(history, name, subject, receipt, report)
            row = report["rows"][0]
            print(area, name, report["status"], row["basis"], *row["reasons"])
            results.append(proc.returncode == 0 and report["status"] == "pass")
    return all(results)


def read_handbook(out, history):
    """Check the actual rendered artifact against a separately generated structured view."""
    cli = [sys.executable, "-B", HERE.parent / "guide"]
    html = out / "handbook.html"
    reference = out / "handbook.json"
    execute(*cli, "build", "--out", html)
    policy = ROOT / "standards/reading.yaml"
    profile = ROOT / "standards/reading.contract.yaml"
    run = subprocess.run([CLI, "run", policy, html, "--profile", profile, "--json",
                          "--save", out / "reading.json", "--", "node", UI / "handbook.mjs", reference],
                         stdout=subprocess.PIPE, cwd=ROOT)
    (out / "reading-report.json").write_bytes(run.stdout)
    report = json.loads(run.stdout)
    record(history, "reading", html, out / "reading.json", report)
    print("design reading", report["status"], *report["rows"][0]["reasons"])
    return run.returncode == 0 and report["status"] == "pass"


def check(out, selected):
    govern(out)
    if selected in ("all", "review"):
        print(execute(sys.executable, "-B", HERE / "review/test_review.py").decode().strip())
    if selected == "review":
        return
    cli = [sys.executable, "-B", HERE.parent / "guide"]
    reference = out / "handbook.json"
    reference.write_bytes(execute(*cli, "export"))
    pages = {p["slug"]: p for p in json.loads(reference.read_bytes())}
    history = []
    results = [capture(area, out, pages, history) for area in ("writing", "design") if selected in ("all", area)]
    if selected in ("all", "design"):
        results.append(read_handbook(out, history))
    ledger = out / "history.json"
    ledger.write_text(json.dumps(history, indent=2))
    if selected == "all":
        library = out / "library"
        execute(*cli, "portal", "--history", ledger, "--out", library)
        replay = json.loads((library / "catalog.json").read_bytes())
        passed = {page["slug"] for page in replay if any(r["status"] == "pass" for r in page["observations"])}
        expected = {name for area in ("writing", "design") for group in PROBES[area].values() for name in group}
        results.append(passed == expected | {"reading"})
        print(f"Handbook replay confirmed {len(passed)} passing decisions")
    if not all(results):
        raise SystemExit("Product observations include a failure or gap. Inspect the reports.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, help="new directory outside the source tree for retained evidence")
    parser.add_argument("--area", choices=["all", *PROBES], default="all")
    args = parser.parse_args()
    if args.out:
        args.out.mkdir()
        check(args.out.resolve(), args.area)
    else:
        with tempfile.TemporaryDirectory() as tmp:
            check(Path(tmp), args.area)
