"""Exercise structural scores, editorial freshness and stored reviews through the real CLI."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
PORTAL = ".seikika/writing"
RECIPE = ".seikika/writing-skill.json"
RUBRIC = "writing-quality"
PAGE = "npm/site/src/content/docs/operators/standards.md"
ENTITY = "site-page:" + PAGE


def require(ok, value):
    if not ok:
        raise ValueError(value)


def exercise(root, binary):
    # Quote paths start at the checkout root, two levels above the writing portal.
    subprocess.run(["git", "init", "--template=", "-q"], cwd=root, check=True)
    scope = json.loads((ROOT / ".seikika/writing-scope.json").read_text())
    paths = {RECIPE, PORTAL, ".seikika/writing-rubric.yaml", ".seikika/writing-scope.json",
             ".seikika/standards/site.yaml", ".seikika/assessments/writing-quality",
             "npm/site/src", "npm/site/astro.config.mjs"}
    for files in scope["pages"].values():
        paths.update(files)
    for name in sorted(paths):
        src, dst = ROOT / name, root / name
        dst.parent.mkdir(parents=True, exist_ok=True)
        if src.is_dir():
            shutil.copytree(src, dst, dirs_exist_ok=True)
        else:
            shutil.copy2(src, dst)
    def cli(*args, expected=0):
        env = dict(os.environ, SEIKIKA_CONNECTORS_DIR=str(binary.parent))
        r = subprocess.run([binary, *args], cwd=root, env=env, capture_output=True, text=True)
        require(r.returncode == expected, (args, r.returncode, r.stdout, r.stderr))
        return r.stdout

    observations = []
    def check(label, state, verdict=None):
        data = json.loads(cli("skills", "check", RECIPE, ENTITY))
        editorial = data["assessment"]
        require(editorial["state"] == state and editorial.get("verdict") == verdict, editorial)
        require(data["level"] == "gold" and set(data["rules"].values()) == {"pass"}, data)
        cli("report", PORTAL, "-o", "web", "--out", "report")
        report = json.loads((root / "report/report.json").read_text())
        fields = report["entities"][ENTITY]["fields"]
        require(fields["writingReviewState"] == state and fields["writingVerdict"] == (verdict or "unknown"), fields)
        observations.append({"case": label, "state": state, "currentVerdict": verdict, "structuralLevel": "gold"})
        return editorial

    # Seed a disposable review at the current revision. CI exercises state
    # transitions even when a genuine published review is due for renewal.
    brief = json.loads(cli("assess", "brief", ENTITY, "--portal", PORTAL, "--rubric", RUBRIC, "-o", "json"))
    record = root / PORTAL / brief["file"]
    record.parent.mkdir(parents=True, exist_ok=True)
    record.write_text("\n".join([
        "apiVersion: seikika.com/assessment/v1",
        f"entity: {ENTITY}", f"rubric: {RUBRIC}",
        "subjectHash: " + json.dumps(brief["subjectHash"]),
        "rubricHash: " + json.dumps(brief["rubricHash"]),
        'assessor: {kind: agent, name: lifecycle-fixture, model: fixture}',
        'at: "2026-11-28"', "summary: Synthetic lifecycle fixture", "verdicts:",
        *[line for criterion in brief["rubric"]["criteria"] for line in (
            "- criterion: " + criterion["name"], "  verdict: unsure",
            "  reason: Synthetic fixture lacks supporting evidence.",
            "  suggestion: Supply the missing evidence.")], "",
    ]))
    check("seeded review", "fresh", "unsure")
    saved = record.read_bytes()
    record.unlink()
    check("missing assessment", "missing")
    record.write_bytes(saved)
    record.write_bytes(saved)
    check("identical record written twice", "fresh", "unsure")
    page = root / PAGE
    before = page.read_text()
    require("case.head" in before, PAGE)
    page.write_text(before.replace("case.head", "case.lastEvent"))
    check("prose-only incorrect field", "stale")
    page.write_text(before)
    guide = root / scope["guide"]
    old = guide.read_bytes()
    guide.write_bytes(old + b"\nClarify prerequisites.\n")
    check("writing standard changed", "stale")
    guide.write_bytes(old)
    receipt = root / ".seikika/writing-evidence/standards.json"
    old = receipt.read_bytes()
    receipt.write_bytes(old + b"\n")
    check("supporting evidence changed", "stale")
    receipt.unlink()
    check("required evidence unavailable", "stale")
    cli("assess", "brief", ENTITY, "--portal", PORTAL, "--rubric", RUBRIC, expected=2)
    receipt.write_bytes(old)
    rubric = root / ".seikika/writing-rubric.yaml"
    old = rubric.read_text()
    # Criteria carry revisions (D01M92BWVFY8EDK7BBMXPY80K1G): rewording one keeps its verdict,
    # and only a higher revision asks the question again.
    rubric.write_text(old.replace("Can the intended reader", "Can the specified reader"))
    check("rubric criterion reworded", "fresh", "unsure")
    revised = old.replace("- name: audience-fit\n      revision: 1", "- name: audience-fit\n      revision: 2")
    require(revised != old, "audience-fit revision")
    rubric.write_text(revised)
    check("rubric criterion revised", "stale")
    rubric.write_text(old)
    # Under a revisioned rubric each verdict carries the revision it answered (1 when absent), so
    # a record without the whole rubric's hash is judged by its verdicts and stays current.
    record.write_bytes(b"".join(line for line in saved.splitlines(keepends=True)
                               if not line.startswith(b"rubricHash:")))
    check("record without a rubric hash", "fresh", "unsure")
    record.write_bytes(saved)
    unrelated = root / "npm/site/src/content/docs/operators/compiled-skills.md"
    unrelated.write_text(unrelated.read_text() + "\nUnrelated prose change.\n")
    check("unrelated page edit", "fresh", "unsure")
    outside = "site-page:npm/site/src/content/docs/philosophy/index.md"
    cli("assess", "brief", outside, "--portal", PORTAL, "--rubric", RUBRIC, expected=2)
    rows = json.loads(cli("assess", "check", PORTAL, "--rubric", RUBRIC, "-o", "json"))["rubrics"][RUBRIC]
    require({r["entity"] for r in rows} == {"site-page:" + path for path in scope["pages"]}, rows)
    return {"cases": observations, "scopedPopulation": len(rows)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/seikika")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    start = time.monotonic()
    with tempfile.TemporaryDirectory() as tmp:
        result = exercise(Path(tmp), args.binary.resolve())
    result["elapsedSeconds"] = round(time.monotonic() - start, 3)
    args.out.write_text(json.dumps(result, indent=2) + "\n")
    print(result["elapsedSeconds"], "seconds;", len(result["cases"]), "agreement checks")
