"""E2: discover units from ecosystem manifests and compare with what a portal declares by hand.

    python3 e2_units.py CHECKOUT OUT_DIR [--extra ECO=MANIFEST ...]
        [--hand GROUP=GLOB,GLOB ...] [--entities FILE.ndjson] [--exclude GLOB ...]

`--hand` gives the `units` groups a portal lists by hand (the languages package's `units`), so
the script can say which hand-listed directories discovery finds and which it doesn't.
`--entities` is NDJSON of the portal's own records with a `path` or a `name` (the workspace
connector's `crate` and `package-json` records), so the script can say which entities attach to
a discovered unit. `--exclude` drops units whose manifest matches a glob (`fnmatch`, so `*`
crosses `/`). Writes `units.json` and `summary.json` to OUT_DIR and prints the summary.
"""

from __future__ import annotations

import argparse
import fnmatch
import json
import time
from collections import Counter
from pathlib import Path, PurePosixPath

from linguist import tracked
from units import discover, projects


def hand_dirs(paths: list[str], globs: list[str]) -> set[str]:
    """Directories a hand-written glob names that hold at least one tracked file."""
    dirs = {str(PurePosixPath(p).parent) for p in paths}
    every = set()
    for d in dirs:
        parts = d.split("/")
        every |= {"/".join(parts[:i]) for i in range(1, len(parts) + 1)}
    every.add(".")

    def seg_match(d: str, g: str) -> bool:
        # `*` stays within one path segment, as in the languages package's `units` globs.
        ds, gs = d.split("/"), g.split("/")
        return len(ds) == len(gs) and all(
            fnmatch.fnmatchcase(x, y) for x, y in zip(ds, gs)
        )

    return {d for d in every for g in globs if seg_match(d, g)}


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("checkout", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--extra", action="append", default=[])
    ap.add_argument("--hand", action="append", default=[])
    ap.add_argument("--entities", type=Path)
    ap.add_argument(
        "--exclude",
        action="append",
        default=[],
        help="a policy glob, such as experiments/**",
    )
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)

    paths = tracked(a.checkout)
    start = time.perf_counter()
    units = discover(a.checkout, paths, dict(e.split("=", 1) for e in a.extra))
    excluded = [
        u for u in units if any(fnmatch.fnmatchcase(u.manifest, g) for g in a.exclude)
    ]
    units = [u for u in units if u not in excluded]
    discovery = time.perf_counter() - start
    start = time.perf_counter()
    innermost = Counter()
    only_repo = Counter()
    for p in paths:
        own = projects(p, units)
        innermost[own[0].ecosystem if own else "root only"] += 1
        if not own:
            only_repo[p.split("/")[0] if "/" in p else "(root files)"] += 1
    resolve = time.perf_counter() - start

    (a.out / "units.json").write_text(
        json.dumps([u.__dict__ for u in units], indent=1) + "\n"
    )
    by_eco = Counter(u.ecosystem for u in units)
    members = Counter(u.ecosystem for u in units if u.member)
    non_members = Counter(u.ecosystem for u in units if u.member is False)
    depth = Counter(
        len(projects(u.path + "/x", units))
        for u in units
        if u.ecosystem != "repository" and not u.root
    )
    multi = Counter(u.path for u in units if u.path != ".")
    summary: dict = {
        "checkout": str(a.checkout),
        "files": len(paths),
        "units": dict(by_eco.most_common()),
        "excludedByPolicy": len(excluded),
        "workspaceMembers": dict(members),
        "notMembers": dict(non_members),
        "notMemberExamples": [u.manifest for u in units if u.member is False][:8],
        "nestingDepth": dict(sorted(depth.items())),
        "directoriesWithSeveralEcosystems": sum(1 for v in multi.values() if v > 1),
        "severalEcosystemsExamples": [d for d, v in multi.items() if v > 1][:6],
        "ecosystemPairs": dict(
            Counter(
                " + ".join(sorted(u.ecosystem for u in units if u.path == d))
                for d, v in multi.items()
                if v > 1
            ).most_common(5)
        ),
        "workspaceRoots": [u.manifest for u in units if u.root],
        "filesByInnermostEcosystem": dict(innermost.most_common()),
        "filesInNoProjectTop": dict(only_repo.most_common(10)),
        "discoverySeconds": round(discovery, 3),
        "resolveMsPerFile": round(1000 * resolve / max(len(paths), 1), 4),
    }

    if a.hand:
        dirs = {u.path for u in units}
        hand = {}
        for h in a.hand:
            group, globs = h.split("=", 1)
            listed = hand_dirs(paths, globs.split(","))
            hand[group] = {
                "handListed": len(listed),
                "discovered": len(listed & dirs),
                "missedByDiscovery": sorted(listed - dirs),
            }
        npm_dirs = {u.path for u in units if u.ecosystem == "npm"}
        listed_npm = set()
        for h in a.hand:
            group, globs = h.split("=", 1)
            if group == "npm-package":
                listed_npm = hand_dirs(paths, globs.split(","))
        hand["npm-package"]["discoveredButNotListed"] = sorted(npm_dirs - listed_npm)
        summary["hand"] = hand

    if a.entities:
        attached, missing = Counter(), []
        by_name = {(u.ecosystem, u.name) for u in units}
        by_path = {u.manifest for u in units} | {u.path for u in units}
        for line in a.entities.read_text().splitlines():
            rec = json.loads(line)
            d = rec.get("data", {})
            ok = (d.get("path") in by_path) or (
                ("cargo", d.get("name")) in by_name and rec["kind"] == "crate"
            )
            if ok:
                attached[rec["kind"]] += 1
            else:
                missing.append(rec["externalId"])
        summary["entities"] = {"attached": dict(attached), "notAttached": missing}

    (a.out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
