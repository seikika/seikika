"""Replay against verified inert trees with the checkout's CLI and connectors."""

from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import hashlib
import json
import runpy
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / "adoption-execution"
sys.path.insert(0, str(OLD))
old = runpy.run_path(str(OLD / "run.py"))
sys.path.pop(0)
prior = old["prior"]

CASES = (
    "base",
    "limit",
    "growth",
    "sparse",
    "omit-first",
    "coupled",
    "hidden",
    "refresh",
    "retire",
    "loss",
    "weak",
    "drift",
    "drift-safe",
    "blind",
    "stale",
    "stale-safe",
    "citation",
    "citation-gap",
    "assertion",
    "new",
)
MANIFEST = ".seikika/seikika.yaml"


def replace(path, a, b):
    s = path.read_text()
    assert s.count(a) == 1
    path.write_text(s.replace(a, b))


def refresh(root, ext):
    prior["command"](root, "git", "add", "-f", "-A", "--", ".", ":(exclude).seikika/**")
    return old["tracked"](root, ext)


def silver(base, files, ext, first, last):
    prior["review"](base, "silver")
    before = old["observe"](base, files)
    assert before["level"] == "silver"
    cases = {}
    for name in old["FAULTS"] + old["CLEAN"]:
        with tempfile.TemporaryDirectory() as tmp:
            root = shutil.copytree(base, Path(tmp) / "case")
            path = old["edit"](root, name, ext, first, last)
            roster = refresh(root, ext)
            old["enroll"](root, roster)
            cases[name] = dict(
                path=path,
                after=old["observe"](root, roster, path),
                added=sorted(set(roster) - set(files)),
                removed=sorted(set(files) - set(roster)),
            )
    return dict(before=before, cases=cases)


def test(root):
    p = subprocess.run(
        ["seikika", "test", ".seikika"],
        cwd=root,
        text=True,
        capture_output=True,
        timeout=120,
    )
    lines = p.stdout.splitlines()
    assert p.returncode in (0, 1) and len(lines) in (2, 3), (p.stderr, lines)
    if p.returncode:
        assert (
            lines[1].startswith("FAIL  runtime-size: a 501-line fixture")
            and "Bool(false)" in lines[1]
            and lines[-1] == "1 passed, 1 failed"
        ), lines
    else:
        assert lines[-1] == f"{len(lines) - 1} passed, 0 failed", lines
    return p.stdout.strip()


def capture(root, ext, roster):
    p = subprocess.run(
        ["seikika", "report", ".seikika", "-o", "json"],
        cwd=root,
        text=True,
        capture_output=True,
        timeout=180,
    )
    assert p.returncode in (0, 1), p.stderr
    doc = json.loads(p.stdout)
    assert not doc["fixtures"] and not doc["skippedConnectors"]
    cov = doc["coverage"]["file-size"]
    assert cov["expected"] == len(roster) and cov["status"] in (
        "complete",
        "incomplete",
    )
    assert p.returncode == int(cov["status"] == "incomplete")
    scores = doc["scores"]
    adoption = scores["repo-adoption"]["portal:acme"]
    rules = adoption["rules"]
    pin = scores["meta-rule"]["rule:acme/file-size/within-limit"]["rules"][
        "pins-both-outcomes"
    ]
    actual = {
        k.removeprefix("file-size:"): v["rules"]["within-limit"]
        for k, v in scores["file-size"].items()
        if k.endswith("." + ext)
    }
    assert all(v in ("pass", "fail") for v in actual.values())
    return dict(
        actual=actual,
        coverage=cov["status"],
        missing=cov.get("missing", []),
        execution=rules["execution-coverage"],
        review=rules["current-assessment"],
        level=adoption["level"],
        pin=pin,
    )


def snapshot(root, paths):
    data = {p: (root / p).read_bytes() for p in paths}
    sha = hashlib.sha256(
        json.dumps(
            [(p, hashlib.sha256(b).hexdigest()) for p, b in sorted(data.items())]
        ).encode()
    ).hexdigest()
    return sha, {p: len(b.splitlines()) for p, b in data.items()}


def scenario(root, name, review, ext, files, first, last, tests):
    weak = name in ("weak", "blind")
    if weak:
        fixture = root / ".seikika/fixtures/file-size.ndjson"
        for a, b in (("500", "400"), ("501", "600")):
            replace(fixture, '"lines": ' + a, '"lines": ' + b)
    drift = name in ("drift", "blind", "drift-safe")
    if drift:
        replace(root / MANIFEST, "limit: 500", "limit: 501")
    if name.startswith("citation"):
        replace(root / review, "languages:", "absent citation:")
    edit = {
        "coupled": "omit-first",
        "citation-gap": "omit-first",
        "refresh": "hidden",
        "loss": "retire",
        "drift": "growth",
        "blind": "growth",
        "drift-safe": "limit",
        "new": "component",
    }.get(name, name)
    if edit in old["FAULTS"] + old["CLEAN"]:
        old["edit"](root, edit, ext, first, last)
    current = refresh(root, ext)
    roster = current if name in ("retire", "loss", "refresh") else files
    if name in ("coupled", "sparse"):
        roster = [p for p in files if p != first]
    old["enroll"](root, roster)
    kind = "single" if name == "assertion" else "weak" if weak else "strong"
    if kind not in tests:
        # Calibrate each fixture set against the reference policy and a +1 mutant.
        assert not drift
        baseline = test(root)
        replace(root / MANIFEST, "limit: 500", "limit: 501")
        mutant = test(root)
        replace(root / MANIFEST, "limit: 501", "limit: 500")
        tests[kind] = dict(baseline=baseline, mutant=mutant)
    suite = test(root)
    observed, _ = snapshot(root, current)
    result = capture(root, ext, roster)
    if name.startswith("stale"):
        old["edit"](root, "growth" if name == "stale" else "limit", ext, first, last)
    intended, counts = snapshot(root, current)
    return dict(
        **result,
        counts=counts,
        observed=observed,
        intended=intended,
        roster=roster,
        approved=[last] if name == "retire" else [],
        fixture=kind,
        suite=suite,
    )


def tree(repo, sources):
    ref = json.loads((OLD / "observations.json").read_text())[repo]
    ext = prior["REPOS"][repo]
    files, first, last = ref["files"], ref["first"], ref["last"]
    with tempfile.TemporaryDirectory() as tmp:
        base = Path(tmp) / "tree"
        prior["prepare"](base, repo, sources)
        assert old["tracked"](base, ext) == files
        replace(
            base / MANIFEST,
            "name: acme,",
            "name: acme, expectedInventories: {file-size: enrolled.json},",
        )
        old["enroll"](base, files)
        review = prior["review"](base, "gold").relative_to(base)
        tests = {}
        rows = {}
        for name in CASES:
            with tempfile.TemporaryDirectory() as work:
                root = shutil.copytree(base, Path(work) / "tree")
                rows[name] = scenario(
                    root, name, review, ext, files, first, last, tests
                )
                print(repo, name, flush=True)
        return dict(
            tests=tests, rows=rows, silver=silver(base, files, ext, first, last)
        )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Enable assertions")
    sources, output = map(Path, sys.argv[1:])
    repos = prior["REPOS"]
    with ThreadPoolExecutor(max_workers=4) as pool:
        data = dict(
            zip(
                repos,
                pool.map(lambda r: tree(r, sources.resolve()), repos),
                strict=True,
            )
        )
    output.write_text(json.dumps(data, separators=(",", ":")) + "\n")
