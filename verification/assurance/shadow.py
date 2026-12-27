"""Check the published amendment report against independent comparison processes."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from time import perf_counter_ns

try:
    import resource
except ImportError:  # Windows
    resource = None

# Both engines are local. No code comes from either adoption tree.
sys.path.insert(0, str(Path(os.environ.get(
    "SPEC_DIR", Path(__file__).resolve().parents[2] / "openclausespec")).resolve()))
from differential import canonical
from impact import compare
from reference import load_clause, read_json

HERE = Path(__file__).resolve()
ROOT = HERE.parents[1]


def worker():
    for line in sys.stdin.buffer:
        request = read_json(line)
        print(json.dumps(compare(**request)))


def child_cpu():
    if resource:
        usage = resource.getrusage(resource.RUSAGE_CHILDREN)
        return usage.ru_utime + usage.ru_stime


def measure(command, payload, cases):
    # One isolated child at a time. Include process startup, input and output.
    before = child_cpu()
    start = perf_counter_ns()
    raw = subprocess.check_output(command, input=payload, timeout=60)
    elapsed = perf_counter_ns() - start
    cpu = None if before is None else round((child_cpu() - before) * 1e6)
    rows = [read_json(line) for line in raw.splitlines()]
    if len(rows) != len(cases):
        raise ValueError(f"expected {len(cases)} responses, received {len(rows)}")
    metrics = dict(wall_ns=elapsed, cpu_us=cpu, output_bytes=len(raw))
    return rows, metrics


def inputs(report):
    if not isinstance(report["changes"], list):
        raise ValueError("expected the amendment inventory")
    cases, published, unpaired = [], [], []
    for change in report["changes"]:
        old, new = change["before"], change["after"]
        if old is None or new is None:
            single = old if new is None else new
            if single is None or single["id"] != change["id"] or "semantics" in change:
                raise ValueError("invalid one-sided amendment")
            unpaired.append(change["id"])
            continue
        if old["id"] != new["id"] or new["id"] != change["id"]:
            raise ValueError("amendment identity changed")
        cases.append(dict(previous=old, proposed=new))
        published.append(change["semantics"])
    # Keep a real threshold change active even on a PR with no policy edits.
    policy = ROOT / "trial/evidence/policy"
    old, new = (load_clause((policy / file).read_bytes()) for file in ("suite.yaml", "twelve.yaml"))
    cases.append(dict(previous=old, proposed=new))
    # Moving both lower bounds by one preserves the first relation. Pin
    # the shared endpoint against equality to expose a strict-min mutant.
    exact = dict(old, require=dict(old["require"], passed=old["require"]["passed"]["min"]))
    cases.append(dict(previous=old, proposed=exact))
    return cases, published, unpaired


def run(report, engine):
    cases, published, unpaired = inputs(report)
    payload = b"".join(json.dumps(case, ensure_ascii=False).encode() + b"\n" for case in cases)
    python, timing = measure([sys.executable, "-B", HERE, "--worker"], payload, cases)
    for row, actual in zip(published, python[:len(published)], strict=True):
        if json.dumps(row, sort_keys=True) != json.dumps(actual, sort_keys=True):
            raise ValueError("Python replay differs from the published amendment")
    if any(row["relation"] != "stronger" for row in python[len(published):]):
        raise ValueError("failed threshold control")
    expected = [canonical(c, r) for c, r in zip(cases, python, strict=True)]
    result = dict(amendments=len(published), controls=len(cases) - len(published), unpaired=unpaired,
                  input_sha256=sha256(payload).hexdigest(), input_bytes=len(payload),
                  python=timing, rust=None, matched=0)
    if engine is not None:
        rust, result["rust"] = measure([engine], payload, cases)
        for case, row, baseline in zip(cases, rust, expected, strict=True):
            if canonical(case, row) != baseline:
                raise ValueError(f"Rust disagrees on {case['previous']['id']}")
            result["matched"] += 1
    return result


def build_engine():
    target = Path(os.environ.get("BUILD_DIR", ROOT.parent / "target/verification"))
    if not target.is_absolute():
        target = ROOT / target
    subprocess.run(["cargo", "build", "--locked", "--example", "impact", "--target-dir", target],
                   check=True, cwd=ROOT)
    engine = target / "debug/examples" / ("impact.exe" if os.name == "nt" else "impact")
    return engine


def trial(report):
    return run(report, build_engine())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("amendments", type=Path)
    parser.add_argument("--python-only", action="store_true", help="replay without building or running Rust")
    args = parser.parse_args()
    report = read_json(args.amendments.read_bytes())
    result = run(report, None) if args.python_only else trial(report)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    if sys.argv[1:] == ["--worker"]:
        worker()
    else:
        main()
