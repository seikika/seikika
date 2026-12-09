"""Time the Rust spike cold and check its answers against the Python prototype's.

    python3 bench.py CHECKOUT RULES_DIR [--rounds 3] [--python-cold 8]

Runs `target/release/resolve-spike` once per sample file as a new process, `--rounds` times,
for both unit strategies (`full`, `ancestors`), and records wall time per call and the phase
times the binary reports. Then it compares each answer field by field with:

- `../results/e4-answers.json`, the committed E4 answers (made at an earlier commit, so the
  baseline's commit date may differ), and
- a fresh run of the Python prototype (`../resolve.py`) on the same checkout, which isolates
  differences of the port from differences of the checkout.

Writes `results.json` next to this script and prints a summary.
"""

from __future__ import annotations

import argparse
import json
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
PARENT = HERE.parent
BIN = HERE / "target/release/resolve-spike"
PROFILES = PARENT / "profiles.yaml"
SAMPLE = PARENT / "results/e4-sample.txt"
COMMITTED = PARENT / "results/e4-answers.json"


def pct(xs: list[float], q: float) -> float:
    xs = sorted(xs)
    return round(xs[min(len(xs) - 1, round(q * (len(xs) - 1)))], 2)


def diff(a, b, where: str = "") -> list[str]:
    """Paths at which two JSON values differ; lists compare in order."""
    if isinstance(a, dict) and isinstance(b, dict):
        out = []
        for k in sorted(set(a) | set(b)):
            if k not in a or k not in b:
                out.append(f"{where}.{k}: only in {'rust' if k in a else 'python'}")
            else:
                out += diff(a[k], b[k], f"{where}.{k}")
        return out
    if isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            return [f"{where}: {len(a)} vs {len(b)} items"]
        return [
            d for i, (x, y) in enumerate(zip(a, b)) for d in diff(x, y, f"{where}[{i}]")
        ]
    return [] if a == b else [f"{where}: {a!r} vs {b!r}"]


def run(checkout: Path, path: str, units: str) -> tuple[float, dict, dict]:
    env = {**os.environ, "RESOLVE_SPIKE_TIMINGS": "1"}
    t = time.perf_counter()
    proc = subprocess.run(
        [str(BIN), str(checkout), str(PROFILES), path, "--json", "--units", units],
        capture_output=True,
        text=True,
        env=env,
        check=True,
    )
    wall = 1000 * (time.perf_counter() - t)
    return (
        wall,
        json.loads(proc.stdout),
        json.loads(proc.stderr.strip().splitlines()[-1]),
    )


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("checkout", type=Path)
    ap.add_argument("rules", type=Path)
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--python-cold", type=int, default=8)
    a = ap.parse_args()
    paths = [p for p in SAMPLE.read_text().split() if p]

    sys.path.insert(0, str(PARENT))
    from resolve import (
        Context,
        resolve,
    )  # the Python prototype, for a same-checkout reference

    ctx = Context(a.rules, a.checkout, PROFILES)
    fresh = {p: resolve(ctx, p) for p in paths}
    committed = {x["path"]: x for x in json.loads(COMMITTED.read_text())}

    out: dict = {"files": len(paths), "rounds": a.rounds, "strategies": {}}
    answers: dict[str, dict[str, dict]] = {}
    for units in ("full", "ancestors"):
        walls, phases = [], []
        for _ in range(a.rounds):
            for p in paths:
                wall, ans, ph = run(a.checkout, p, units)
                walls.append(wall)
                phases.append(ph)
                answers.setdefault(units, {})[p] = ans
        out["strategies"][units] = {
            "wallMs": {
                "p50": pct(walls, 0.5),
                "p95": pct(walls, 0.95),
                "max": round(max(walls), 2),
            },
            "phaseMsP50": {
                k: round(statistics.median(ph[k] for ph in phases), 2)
                for k in phases[0]
            },
            "underBudget300ms": sum(w <= 300 for w in walls) / len(walls),
        }

    parity = {}
    for name, ref in (("freshPython", fresh), ("committedE4", committed)):
        diffs = {p: diff(answers["full"][p], ref[p]) for p in paths}
        kinds: dict[str, int] = {}
        for d in diffs.values():
            for x in d:
                kinds[x.split(":")[0]] = kinds.get(x.split(":")[0], 0) + 1
        parity[name] = {
            "identical": sum(not d for d in diffs.values()),
            "differingFields": kinds,
            "example": next((f"{p}: {d[0]}" for p, d in diffs.items() if d), None),
        }
    parity["ancestorsVsFull"] = {
        "identical": sum(
            not diff(answers["ancestors"][p], answers["full"][p]) for p in paths
        )
    }
    out["parity"] = parity

    cold = []
    for p in paths[: a.python_cold]:
        t = time.perf_counter()
        subprocess.run(
            [
                sys.executable,
                str(PARENT / "resolve.py"),
                str(a.rules),
                str(a.checkout),
                str(PROFILES),
                p,
            ],
            capture_output=True,
            check=True,
        )
        cold.append(1000 * (time.perf_counter() - t))
    out["pythonColdMs"] = {
        "n": len(cold),
        "p50": pct(cold, 0.5),
        "max": round(max(cold), 2),
    }
    out["binaryBytes"] = BIN.stat().st_size

    (HERE / "results.json").write_text(json.dumps(out, indent=1) + "\n")
    print(json.dumps({k: v for k, v in out.items() if k != "parity"}, indent=1))
    for name, v in parity.items():
        print(name, v)


if __name__ == "__main__":
    main()
