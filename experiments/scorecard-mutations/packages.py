"""Check whether an identical source edit also breaks its owning package's tests."""

import json
import tempfile
import time
from pathlib import Path

from run import HERE, REV, archive_portal, plan, test


def check(root):
    started = time.monotonic()
    suites, results = {}, []
    for (file, _, _), (row, patch) in plan(root).items():
        path = file.relative_to(root)
        if path.parts[0] != "packages":
            continue
        package = path.parts[1]
        portal = f"packages/{package}/tests"
        if package not in suites:
            code, report = test(root, portal)
            if code or report["failed"] or not report["results"]:
                raise ValueError(portal)
            suites[package] = [[r["file"], r["name"]] for r in report["results"]]
        source = file.read_text()
        try:
            file.write_text(patch)
            code, report = test(root, portal)
        finally:
            file.write_text(source)
        rows = report["results"]
        if [[r["file"], r["name"]] for r in rows] != suites[package]:
            raise ValueError("package assertion roster changed")
        failures = {i: r["error"] for i, r in enumerate(rows) if not r["passed"]}
        if code != int(bool(failures)) or report["failed"] != len(failures):
            raise ValueError("package test status mismatch")
        results.append(dict(**row, package=package, failures=failures))
        print(package, row["rule"], row["edit"], len(failures), flush=True)
    for package in suites:
        if test(root, f"packages/{package}/tests")[0]:
            raise ValueError(package)
    output = dict(
        revision=REV,
        assertions=suites,
        results=results,
        seconds=round(time.monotonic() - started, 2),
    )
    (HERE / "packages.json").write_text(json.dumps(output, indent=2) + "\n")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        archive_portal(root)
        check(root)
