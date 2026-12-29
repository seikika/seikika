#!/usr/bin/env python3
"""Turn an LCOV trace into one portal record for a package.

llvm-cov and coverage.py still report on their own. This module only reads
the LCOV they write and sums the kept files onto the package that owns them.
It is not a scored source file.
"""

from __future__ import annotations

from pathlib import Path
import re
import subprocess


def added_lines(base: str, root: Path) -> dict[str, set[int]]:
    """The lines each file has now and did not have at the merge base with `base`."""
    git = ["git", "-C", str(root)]
    fork = subprocess.check_output([*git, "merge-base", base, "HEAD"], text=True).strip()
    diff = subprocess.check_output(
        [*git, "diff", "--unified=0", "--no-color", "--no-ext-diff", "--no-renames", fork], text=True
    )
    added: dict[str, set[int]] = {}
    path = None
    for line in diff.splitlines():
        if line.startswith("+++ "):
            path = line[6:] if line.startswith("+++ b/") else None
        elif path and (hunk := re.match(r"@@ -\S+ \+(\d+)(?:,(\d+))? @@", line)):
            first = int(hunk[1])
            added.setdefault(path, set()).update(range(first, first + int(hunk[2] or 1)))
    return added


def new_uncovered(labels: list[str], added: dict[str, set[int]], root: Path) -> list[str]:
    """The uncovered lines among `added`, each with its source. A ratchet counts a crate's uncovered
    lines, and earlier ones move with every edit, so its list cannot say which are new."""
    found = []
    for label in labels:
        path, _, span = label.rpartition(":")
        first, _, last = span.partition("-")
        fresh = [n for n in range(int(first), int(last or first) + 1) if n in added.get(path, ())]
        if fresh:
            source = (root / path).read_text(encoding="utf-8").splitlines()
            found += [f"{path}:{n}: {source[n - 1].strip()}" for n in fresh]
    return found


def rust_sources(crate: str):
    """Keep a crate's own Rust sources: `crate` is its path, `crates/<name>`.

    Its tests, build scripts and the other crates its tests load are not
    counted on it. Generated code under `target/` is not either.
    """
    prefix = crate.rstrip("/") + "/src/"
    return lambda path: path.startswith(prefix) and path.endswith(".rs")


def python_source(path: str) -> bool:
    """The collector the coverage job runs. Its unittest needs no seikika binary."""
    return path == "packages/infrastructure/collect.py"


def coverage_records(lcov: str, tool: str, root: str, keep, package: dict) -> list[dict]:
    """One record for `package` (`name` and `path`), summing every kept file.

    `root` strips absolute LCOV paths. Uncovered lines are `path:range` so the
    evidence names the file. Without any counted lines, return no record.
    """
    grouped: dict[str, dict[int, int]] = {}
    order: list[str] = []
    path = None
    lines: dict[int, int] = {}

    def finish() -> None:
        nonlocal path, lines
        if path is not None:
            rel = relativize(path, root)
            if keep(rel):
                if rel not in grouped:
                    grouped[rel] = {}
                    order.append(rel)
                for number, hits in lines.items():
                    grouped[rel][number] = max(grouped[rel].get(number, 0), hits)
        path = None
        lines = {}

    for raw in lcov.splitlines():
        if raw.startswith("SF:"):
            finish()
            path = raw[3:]
        elif raw.startswith("DA:") and path is not None:
            number, hits, *_rest = raw[3:].split(",")
            lines[int(number)] = int(hits)
        elif raw == "end_of_record":
            finish()
    finish()
    if not any(grouped.values()):
        return []
    return [package_summary(order, grouped, tool, package)]


def relativize(path: str, root: str) -> str:
    path = path.replace("\\", "/")
    root = root.replace("\\", "/").rstrip("/")
    prefix = root + "/"
    if path.startswith(prefix):
        return path[len(prefix):]
    try:
        return Path(path).resolve().relative_to(Path(root).resolve()).as_posix()
    except (ValueError, OSError):
        return path


def package_summary(
    order: list[str], grouped: dict[str, dict[int, int]], tool: str, package: dict,
) -> dict:
    labels: list[str] = []
    total = 0
    uncovered = 0
    for path in order:
        lines = grouped[path]
        total += len(lines)
        missing = [number for number in sorted(lines) if lines[number] == 0]
        uncovered += len(missing)
        labels.extend(f"{path}:{label}" for label in ranges(missing))
    covered = total - uncovered
    return {
        "name": package["name"],
        "path": package["path"],
        "tool": tool,
        "linePercent": (covered * 100 + total // 2) // total,
        "uncoveredLines": labels,
        "uncoveredLineCount": uncovered,
    }


def ranges(lines: list[int]) -> list[str]:
    out: list[str] = []
    start = previous = None
    for line in lines:
        if start is None:
            start = previous = line
        elif line == previous + 1:
            previous = line
        else:
            out.append(str(start) if start == previous else f"{start}-{previous}")
            start = previous = line
    if start is not None:
        out.append(str(start) if start == previous else f"{start}-{previous}")
    return out
