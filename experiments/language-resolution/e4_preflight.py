"""E4: a policy-only preflight answer for each file of a sample, and how long it takes.

    python3 e4_preflight.py RULES_DIR CHECKOUT PROFILES SAMPLE.txt OUT_DIR [--cold N]

SAMPLE.txt holds one repository-relative path per line (the 32 files of the preflight
evaluation, docs/research-log/2026-12-08-preflight-collects-what-can-change-its-answer.md).
Three timings:

- `load`: building the Context once (Linguist's rules, the profiles, unit discovery, the
  baseline): what a compiled-in registry and a long-lived process would mostly not pay;
- `warm`: resolving one path with the Context loaded;
- `cold`: `python3 resolve.py PATH` as a new process, the whole cost of one CLI call in Python,
  for the first N files (default 8).

An answer is empty when it names no standard and no check.
"""

from __future__ import annotations

import argparse
import json
import statistics
import subprocess
import sys
import time
from pathlib import Path

from resolve import Context, resolve


def pct(xs: list[float], q: float) -> float:
    xs = sorted(xs)
    return xs[min(len(xs) - 1, round(q * (len(xs) - 1)))]


def main() -> None:
    ap = argparse.ArgumentParser()
    for a in ("rules", "checkout", "profiles", "sample", "out"):
        ap.add_argument(a, type=Path)
    ap.add_argument("--cold", type=int, default=8)
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    paths = [p for p in a.sample.read_text().split() if p]

    t = time.perf_counter()
    ctx = Context(a.rules, a.checkout, a.profiles)
    load = time.perf_counter() - t

    answers, warm = [], []
    for p in paths:
        t = time.perf_counter()
        ans = resolve(ctx, p)
        warm.append(1000 * (time.perf_counter() - t))
        answers.append(ans)

    cold = []
    here = Path(__file__).parent
    for p in paths[: a.cold]:
        t = time.perf_counter()
        subprocess.run(
            [
                sys.executable,
                str(here / "resolve.py"),
                str(a.rules),
                str(a.checkout),
                str(a.profiles),
                p,
            ],
            capture_output=True,
            check=True,
        )
        cold.append(1000 * (time.perf_counter() - t))

    rows = []
    for ans in answers:
        cards = sorted({s["scorecard"] for s in ans["standards"]})
        rows.append(
            {
                "path": ans["path"],
                "language": ans["language"],
                "dialect": ans["dialect"],
                "innermostUnit": next(
                    (
                        f"{u['ecosystem']} {u['path']}"
                        for u in ans["units"]
                        if u["path"] != "."
                    ),
                    ".",
                ),
                "standards": len(cards),
                "fromBaseline": sum(1 for s in ans["standards"] if s.get("level")),
                "checks": len(ans["checks"]),
                "lab": sum(1 for c in ans["checks"] if c["data"] == "lab"),
                "excluded": ans["excluded"],
                "empty": not cards and not ans["checks"],
                "scorecards": cards,
            }
        )
    summary = {
        "files": len(paths),
        "loadMs": round(1000 * load),
        "warmMs": {
            "p50": round(statistics.median(warm), 2),
            "p95": round(pct(warm, 0.95), 2),
            "max": round(max(warm), 2),
        },
        "coldMs": {
            "n": len(cold),
            "p50": round(statistics.median(cold)),
            "max": round(max(cold)),
        }
        if cold
        else None,
        "empty": [r["path"] for r in rows if r["empty"]],
        "rows": rows,
    }
    (a.out / "answers.json").write_text(json.dumps(answers, indent=1) + "\n")
    (a.out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps({k: v for k, v in summary.items() if k != "rows"}, indent=2))
    for r in rows:
        print(
            f"{r['path'][:58]:58} {str(r['language'])[:10]:10} {str(r['dialect'] or '')[:14]:14} "
            f"{r['innermostUnit'][:34]:34} std={r['standards']:2} base={r['fromBaseline']:2} "
            f"chk={r['checks']} lab={r['lab']} {'EXCL ' + r['excluded'] if r['excluded'] else ''}{' EMPTY' if r['empty'] else ''}"
        )


if __name__ == "__main__":
    main()
