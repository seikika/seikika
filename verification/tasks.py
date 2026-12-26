"""Run verification steps with literal arguments on every shell supported by mise."""

import argparse
from difflib import unified_diff
import os
from pathlib import Path
import subprocess
import sys


def python(script, *args, **options):
    return subprocess.run([sys.executable, "-B", script, *args], check=True, **options)


def check(cli):
    python("tests/boundaries.py")
    subprocess.run(["cargo", "fmt", "--all", "--check"], check=True)
    subprocess.run(["cargo", "clippy", "--locked", "--workspace", "--all-targets", "--", "-D", "warnings"], check=True)
    subprocess.run(["cargo", "test", "--locked", "--workspace"], check=True)
    subprocess.run(["cargo", "test", "--locked", "--example", "impact"], check=True)
    python("tests/live.py", cli)


def demo(cli):
    python("examples/demo.py", cli)


def replay(cli):
    impact = Path(os.environ["SPEC_DIR"]) / "impact.py"
    python("trial/replay.py", cli, "trial/evidence", "--impact", impact)
    python("trial/transfer.py", cli, "replay", "trial/transfer.json")


def meta(cli):
    spec = Path(os.environ["SPEC_DIR"])
    clauses = sorted(Path("standards").glob("*.yaml"))
    if not clauses:
        sys.exit("No verification standards found")
    python(spec / "impact.py", "analyze", *clauses, "--format", "text")
    subprocess.run(["cargo", "build", "--locked", "--example", "impact"], check=True)
    engine = Path(cli).parent / "examples" / ("impact.exe" if os.name == "nt" else "impact")
    python(spec / "differential.py", engine, "--standards", "standards")
    python("tests/test_conformance.py")
    python("tests/conformance.py", spec, cli)
    python("tests/meta.py", spec, cli)
    python("tests/amendment.py", spec, "--shadow")


def handbook(cli):
    python("../experiments/benchmark-authoring/test_claims.py")
    python("../experiments/professional-use/verify_use.py", env={**os.environ, "VERIFY": cli})
    python("guide/test_guide.py", cli)
    python("guide/test_inspection.py")
    python("product/design/test_panel.py", cli)


def benchmark(cli):
    controls = Path("../benchmark/controls.json")
    expected = controls.read_text(encoding="utf-8")
    actual = python("trial/benchmark.py", cli, "--controls", stdout=subprocess.PIPE, text=True).stdout
    if actual != expected:
        sys.stderr.writelines(unified_diff(expected.splitlines(True), actual.splitlines(True),
                                          fromfile=str(controls), tofile="observed controls"))
        sys.exit("Benchmark controls changed")
    python("trial/benchmark.py", cli)


if __name__ == "__main__":
    tasks = {task.__name__: task for task in (check, demo, replay, meta, handbook, benchmark)}
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("task", choices=tasks)
    args = parser.parse_args()
    cli = os.environ["VERIFY_CLI"]
    if os.name == "nt":
        cli += ".exe"
    tasks[args.task](cli)
