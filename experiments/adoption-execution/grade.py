"""Independent target matching on a compact projection of CLI observations."""

import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
FAULTS = (
    "growth",
    "component",
    "omit-first",
    "omit-last",
    "hidden",
    "language",
    "assertion",
)
CLEAN = ("limit", "small", "docs", "rename", "retire")
PIN = "meta-rule/rule:acme/file-size/within-limit/pins-both-outcomes"
ASSIGN = "repo-adoption/portal:acme/assigned-files"


def signals(row):
    return set(row["failures"]) | {
        f"{kind}/{subject}"
        for kind in ("missing", "skipped", "unknown")
        for subject in row[kind]
    }


def alarm(case, path, before, after):
    new = signals(after) - signals(before)
    if case in CLEAN:
        return bool(new)
    if case == "language":
        return ASSIGN in new and any(
            t.endswith(" at " + path) for t in after["assignment"]
        )
    if case == "assertion":
        return PIN in new
    if case not in FAULTS:
        raise ValueError(case)
    failed = f"file-size/file-size:{path}/within-limit" in new
    missing = f"missing/file-size:{path}" in new
    if case == "hidden":
        return failed or missing
    return missing if case.startswith("omit-") else failed


def calibrate():
    blank = dict(failures=[], missing=[], skipped=[], unknown=[], assignment=[])
    seen = dict(blank, missing=["file-size:src/a.rs"])
    wrong = dict(blank, missing=["file-size:src/b.rs"])
    shortcut = dict(blank, failures=["repo-adoption/portal:acme/execution-coverage"])
    cases = {
        "hit": (blank, seen),
        "wrong": (blank, wrong),
        "generic": (blank, shortcut),
        "stale": (seen, seen),
        "clean": (blank, blank),
    }
    results = {
        key: alarm("omit-first", "src/a.rs", a, b) for key, (a, b) in cases.items()
    }
    size = dict(blank, failures=["file-size/file-size:src/a.rs/within-limit"])
    assignment = dict(blank, failures=[ASSIGN], assignment=["Elixir at new.exs"])
    results.update(
        size=alarm("growth", "src/a.rs", blank, size),
        missingOnly=alarm("growth", "src/a.rs", blank, seen),
        hidden=alarm("hidden", "src/a.rs", blank, seen),
        wrongLanguage=alarm("language", "other.exs", blank, assignment),
        language=alarm("language", "new.exs", blank, assignment),
        lostPin=alarm("assertion", "", blank, dict(blank, failures=[PIN])),
        unrelated=alarm("assertion", "", blank, shortcut),
        cleanAlert=alarm("rename", "", blank, seen),
    )
    results["benchmarkSha256"] = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
    return results


if __name__ == "__main__":
    print(json.dumps(calibrate(), indent=2))
