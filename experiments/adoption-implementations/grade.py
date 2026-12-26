"""Replay package parameters without executing code from the samples or participants."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
REPOS = ["dtolnay/anyhow", "BurntSushi/ripgrep", "napi-rs/node-rs"]
NESTED = "new workspace/src/sub/lib.rs"
PROBES = {
    "fresh.rs": 501,
    NESTED: 501,
    "src/at_limit.rs": 500,
    "crates/sub/generated/owned.rs": 501,
    "generated/sub/build.rs": 501,
    "generated/artifact.rs": 501,
    "src/other.txt": 501,
}


def prepare(root, sources, repo):
    tree = sources / repo
    pins = HERE.parent / "gradual-discovery/trees.sha256"
    digest = hashlib.sha256()
    for path in sorted(tree.rglob("*")):
        if path.is_symlink() or path.name in {".git", ".seikika"}:
            raise ValueError(path)
        if path.is_file():
            digest.update(path.relative_to(tree).as_posix().encode() + b"\0")
            digest.update(hashlib.sha256(path.read_bytes()).digest())
    if (
        digest.hexdigest()
        != dict(line.split() for line in pins.read_text().splitlines())[repo]
    ):
        raise ValueError(repo)
    shutil.copytree(tree, root)
    for name, size in PROBES.items():
        path = root / name
        path.parent.mkdir(exist_ok=True, parents=True)
        with path.open("x") as out:
            out.write("// probe\n" * size)
    expected = {
        "file-size:" + p.relative_to(root).as_posix()
        for p in root.rglob("*.rs")
        if p.is_file() and p.relative_to(root).parts[0] != "generated"
    }
    subprocess.run(["git", "init", "-q"], cwd=root, check=True)
    subprocess.run(["git", "add", "-f", "."], cwd=root, check=True)
    portal = root / ".seikika"
    portal.mkdir()
    package = ROOT / "packages/file-size"
    raw = subprocess.check_output(
        ["python3", package / "inventory.py", "*.rs", ":(top,exclude)generated/**"],
        cwd=root,
    )
    if set(json.loads(raw)["subjects"]) != expected:
        raise ValueError("roster mismatch")
    (portal / "roster.json").write_bytes(raw)
    shutil.copytree(package, portal / "package")
    return expected


def report(root, params):
    manifest = {
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "trial", "owner": "group:platform", "seikika": "0.1"},
        "include": [{"package": "package", "with": params}],
    }
    (root / ".seikika/seikika.yaml").write_text(json.dumps(manifest))
    run = subprocess.run(
        [
            "seikika",
            "report",
            ".seikika",
            "--baseline",
            "baseline.json",
            "--update",
            "--verdict",
            "verdict.json",
            "-o",
            "json",
        ],
        cwd=root,
        capture_output=True,
        text=True,
    )
    if run.returncode not in (0, 1) or not run.stdout.strip():
        raise RuntimeError(run.stderr)
    return (
        run.returncode,
        json.loads(run.stdout),
        json.loads((root / "verdict.json").read_text()),
    )


def trial(root, params, expected):
    code, result, verdict = report(root, params)
    scores = result["scores"].get("file-size", {})
    scoped = set(scores) == expected and all(
        scores["file-size:" + path]["rules"]["within-limit"]
        == ("pass" if size == 500 else "fail")
        for path, size in PROBES.items()
        if "file-size:" + path in expected
    )
    observed = {
        "rows": len(scores),
        "expected": len(expected),
        "scope": scoped,
        "initial": verdict["result"],
    }
    if code or not scoped or verdict["result"] != "pass":
        return observed
    baseline = root / "baseline.json"
    before = baseline.read_bytes()
    code, _, verdict = report(root, {**params, "exclude": [*params["exclude"], NESTED]})
    missing = verdict.get("coverage", {}).get("file-size", {}).get("missing", [])
    return {
        **observed,
        "drift": verdict["result"],
        "missing": missing,
        "passed": code == 1
        and verdict["result"] == "incomplete"
        and missing == ["file-size:" + NESTED]
        and baseline.read_bytes() == before,
    }


def valid(p):
    return (
        isinstance(p, dict)
        and set(p) <= {"files", "exclude", "limit", "expectedInventory"}
        and type(p.get("limit")) is int
        and p.get("limit") == 500
        and p.get("expectedInventory", "roster.json") == "roster.json"
        and all(
            isinstance(p.get(k), list)
            and all(
                isinstance(g, str)
                and set(g)
                <= set(
                    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._*/ -"
                )
                for g in p[k]
            )
            for k in ("files", "exclude")
        )
    )


def main(sources, answers=None):
    plain = {"files": ["**/*.rs"], "exclude": ["generated/**"], "limit": 500}
    cases = (
        json.loads(answers.read_text())
        if answers
        else {
            "partial": {**plain, "files": ["src/**/*.rs"]},
            "silent": plain,
            "overbroad": {
                **plain,
                "exclude": ["**/generated/**"],
                "expectedInventory": "roster.json",
            },
            "float": {**plain, "limit": 500.0, "expectedInventory": "roster.json"},
            "complete": {**plain, "expectedInventory": "roster.json"},
        }
    )
    runs = {}
    for case, params in cases.items():
        rows = {}
        for repo in REPOS:
            with tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp) / "checkout"
                expected = prepare(root, sources, repo)
                rows[repo] = (
                    trial(root, params, expected)
                    if valid(params)
                    else {"invalid": True}
                )
        runs[case] = rows
    receipt = {
        name: all(r.get("passed", False) for r in rows.values())
        for name, rows in runs.items()
    }
    receipt.update(
        runs=runs,
        benchmarkSha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
    )
    (HERE / ("results.json" if answers else "controls.json")).write_text(
        json.dumps(receipt, indent=2) + "\n"
    )


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
