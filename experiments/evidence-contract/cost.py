"""Measure one SQL fixture in a fresh process. cost.mjs compares the arms."""

import contextlib
import json
from pathlib import Path
import resource
import shutil
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "examples/input-workers"))
from lab import EXPORT, Lab


class MeasuredLab(Lab):
    """Retain the same outcome for comparison after the lab checks each report."""

    def check_scores(self, report, api):
        scores = super().check_scores(report, api)
        self.scores.append(scores)
        return scores


def size(path):
    return sum(file.stat().st_size for file in path.rglob("*") if file.is_file())


def measure(lab, mode):
    lab.scores = []
    cache = lab.root / "cache"
    export = lab.root / "export"
    if mode == "observe-only":
        lab.check_scores(lab.collect(policy="prefer-existing"), "pass")
    elif mode == "offline":
        lab.check_scores(lab.collect(*EXPORT), "pass")
        pin = lab.replay_args()
        lab.db.unlink()

    # Exclude fixture preparation and priming from counts, CPU and wall time.
    # ru_maxrss is a high-water mark and includes priming.
    reads = len(lab.reads())
    starts = len(lab.dispatches())
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    start = time.monotonic()
    lab.scores.clear()
    if mode == "retry":
        # The lab checks both the refusal and the successful retry's scores.
        with contextlib.redirect_stdout(sys.stderr):
            lab.remote()
    else:
        if mode == "offline":
            shutil.copytree(export, lab.root / "download")
        for _ in range(5):
            if mode == "offline":
                result = lab.report("--dataset", "download", *pin)
            else:
                result = lab.collect(policy=mode)
            lab.check_scores(result, "pass")
    elapsed = time.monotonic() - start
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu = after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime
    if mode == "prefer-existing":
        lab.plan["sources"][0]["maxAgeSeconds"] = 1
        lab.collect(policy=mode, refusal="expired planned input")
    return {
        "mode": mode,
        "reads": len(lab.reads()) - reads,
        "dispatches": len(lab.dispatches()) - starts,
        "cacheBytes": size(cache),
        "exportBytes": size(export),
        "copiedBytes": size(lab.root / "download"),
        "wallMs": round(1000 * elapsed),
        "cpuMs": round(1000 * cpu),
        "peakChildKiB": after.ru_maxrss if sys.platform == "linux" else None,
        "scores": lab.scores,
    }


if __name__ == "__main__":
    fixture = MeasuredLab()
    try:
        fixture.setUp()
        print(json.dumps(measure(fixture, sys.argv[1])))
    finally:
        fixture.doCleanups()
