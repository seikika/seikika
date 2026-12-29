"""Measure a fresh CLI process against the starter with warm filesystem caches."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import tempfile
import time

from local import ROOT, TOOLS, VERSION, verify

STARTER = ROOT / "examples/repo-portal-starter"
DOCS = ["README.md", *(f"docs/page{i}.md" for i in range(8))]


def complete(report):
    results = report.get("results", {})
    docs = results.get("docs", {})
    return (
        report.get("fixtures") is False
        and set(results.get("repo-hygiene", {})) == {"repository:sample"}
        and results["repo-hygiene"]["repository:sample"].get("level") == "none"
        and set(docs) == {"doc:" + name for name in DOCS}
        and all(row.get("level") == "bronze" for row in docs.values())
    )


def controls():
    docs = {"doc:" + name: {"level": "bronze"} for name in DOCS}
    report = {
        "fixtures": False,
        "results": {
            "repo-hygiene": {"repository:sample": {"level": "none"}},
            "docs": docs,
        },
    }
    result = {
        "benchmarkSha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        "complete": complete(report),
        "fixture": complete(dict(report, fixtures=True)),
    }
    repo = report["results"]["repo-hygiene"]["repository:sample"]
    repo["level"] = "silver"
    result["wrongGrade"] = complete(report)
    repo["level"] = "none"
    docs.pop("doc:README.md")
    result["missing"] = complete(report)
    return result


def fixture(root, count, env):
    root.mkdir()
    (root / "docs").mkdir()
    portal = root / ".seikika"
    portal.mkdir()
    shutil.copy(STARTER / "seikika.yaml", portal)
    for directory in ("fixtures", "tests"):
        shutil.copytree(STARTER / directory, portal / directory)
    for name in DOCS:
        (root / name).write_text("# Sample\n")
    for i in range(count - len(DOCS)):
        (root / f"file{i}.txt").write_text("sample\n")
    for args in (
        ["init", "-q"],
        ["add", "-f", "."],
        [
            "-c",
            "user.name=Sample",
            "-c",
            "user.email=sample@example.org",
            "commit",
            "-qm",
            "sample",
        ],
    ):
        subprocess.run(["git", *args], check=True, cwd=root, env=env)


def bundle(folder):
    cli = folder / "seikika"
    env = {
        k: v for k, v in os.environ.items() if not k.startswith(("SEIKIKA_", "GIT_"))
    }
    env.update(
        SEIKIKA_CONNECTORS_DIR=str(folder),
        PATH=str(folder) + os.pathsep + env["PATH"],
        GIT_CONFIG_GLOBAL=os.devnull,
        GIT_CONFIG_NOSYSTEM="1",
    )
    version = subprocess.check_output([cli, "--version"], text=True, env=env).strip()
    hashes = {
        tool: hashlib.sha256((folder / tool).read_bytes()).hexdigest() for tool in TOOLS
    }
    return (
        cli,
        env,
        {
            "version": version,
            "cli_bytes": cli.stat().st_size,
            "sha256": hashes,
            "timings": {},
        },
    )


def measure(folders):
    arms = [bundle(folder) for folder in folders]
    for count in (10, 10000):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "sample"
            fixture(root, count, arms[0][1])
            cases = {f"report_{count}": ["report", ".seikika", "-o", "json"]}
            if count == 10:
                cases.update(startup=["--version"], validate=["validate", ".seikika"])
            for name, args in cases.items():
                for i in range(6):
                    for cli, env, result in arms if i % 2 else reversed(arms):
                        start = time.perf_counter_ns()
                        run = subprocess.run(
                            [cli, *args],
                            cwd=root,
                            env=env,
                            capture_output=True,
                            timeout=120,
                        )
                        elapsed = (time.perf_counter_ns() - start) / 1e6
                        if run.returncode:
                            raise SystemExit(run.stderr.decode())
                        if args[0] == "report" and not complete(json.loads(run.stdout)):
                            raise SystemExit(
                                "Missing live starter results or unexpected grades"
                            )
                        if i:
                            timing = result["timings"].setdefault(
                                name, {"samples_ms": []}
                            )
                            timing["samples_ms"].append(elapsed)
                            timing["median_ms"] = statistics.median(
                                timing["samples_ms"]
                            )
    candidate = arms[-1][2]
    output = {
        "host": platform.platform(),
        "candidate": candidate,
        "revision": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
        ).strip(),
        "benchmarkSha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
    }
    if len(arms) == 2:
        baseline = output["baseline"] = arms[0][2]
        for name, timing in candidate["timings"].items():
            timing["change_pct"] = 100 * (
                timing["median_ms"] / baseline["timings"][name]["median_ms"] - 1
            )
    budgets = {"startup": 50, "validate": 250, "report_10": 1000, "report_10000": 5000}
    output["investigate"] = [
        name
        for name, t in candidate["timings"].items()
        if t["median_ms"] > budgets[name] or t.get("change_pct", 0) > 10
    ]
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--controls", action="store_true")
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("candidate", type=Path, nargs="?")
    args = parser.parse_args()
    if args.controls:
        print(json.dumps(controls(), indent=2))
    else:
        folder = args.candidate or ROOT / "target/local" / VERSION
        if not args.candidate:
            verify(folder)
        folders = [args.baseline.resolve()] if args.baseline else []
        print(json.dumps(measure([*folders, folder.resolve()]), indent=2))
