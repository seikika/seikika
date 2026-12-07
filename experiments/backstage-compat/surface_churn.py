#!/usr/bin/env python3
"""Breaking changes per Backstage surface, from each package's published CHANGELOG.md.

Usage: surface_churn.py <packages-dir> <out.json> [--since YYYY-MM-DD]

<packages-dir> holds one unpacked `npm pack @backstage/<name>` per subdirectory
(`<name>/package/CHANGELOG.md`). Release dates come from `npm view <pkg> time --json`.
Prereleases (`-next.N`, nightlies) are skipped, so each change is counted once, in the stable
release that shipped it. A change is breaking when its entry is marked `**BREAKING…**` by the
Changesets convention Backstage uses; entries are de-duplicated by their commit hash."""
import json
import re
import subprocess
import sys
from pathlib import Path

# Which contract each package carries, and who depends on it.
SURFACES = {
    "catalog-model": ("Entity envelope (catalog-info.yaml)", "data"),
    "catalog-client": ("Catalog REST API (client)", "wire"),
    "plugin-catalog-backend": ("Catalog backend (serves the REST API)", "implementation"),
    "plugin-catalog-node": ("EntityProvider and processor extension points", "extension"),
    "backend-plugin-api": ("Backend plugin system", "extension"),
    "backend-common": ("Old backend plugin system (deprecated)", "extension"),
    "backend-defaults": ("Backend service implementations", "implementation"),
    "core-plugin-api": ("Old frontend plugin system", "extension"),
    "frontend-plugin-api": ("New frontend plugin system", "extension"),
    "plugin-catalog-react": ("Catalog frontend components", "extension"),
    "plugin-scaffolder-node": ("Scaffolder action extension points", "extension"),
    "plugin-search-backend-node": ("Search indexer extension points", "extension"),
    "plugin-techdocs-node": ("TechDocs build extension points", "extension"),
    "plugin-permission-common": ("Permission framework types", "extension"),
    "config": ("app-config reader", "data"),
}

STABLE = re.compile(r"^## (\d+\.\d+\.\d+)\s*$")
ENTRY = re.compile(r"^- ([0-9a-f]{7,}): (.*)")
BREAKING = re.compile(r"\*\*BREAKING[A-Z ,]*\*\*", re.IGNORECASE)


def releases(changelog: str):
    """Yield (version, [entry text]) for stable releases only."""
    version, entries, skipping = None, [], True
    for line in changelog.splitlines():
        if line.startswith("## "):
            if version and not skipping:
                yield version, entries
            m = STABLE.match(line)
            version, entries, skipping = (m.group(1) if m else None), [], m is None
            continue
        if not skipping:
            e = ENTRY.match(line)
            if e:
                entries.append((e.group(1), e.group(2)))
    if version and not skipping:
        yield version, entries


def dates(pkg: str) -> dict:
    out = subprocess.run(["npm", "view", f"@backstage/{pkg}", "time", "--json"],
                         capture_output=True, text=True, check=True).stdout
    return json.loads(out)


def main() -> None:
    root, dest = Path(sys.argv[1]), Path(sys.argv[2])
    since = sys.argv[sys.argv.index("--since") + 1] if "--since" in sys.argv else "2024-12-01"
    rows = []
    for pkg, (contract, layer) in SURFACES.items():
        log = root / pkg / "package" / "CHANGELOG.md"
        if not log.is_file():
            continue
        when = dates(pkg)
        latest = json.loads((root / pkg / "package" / "package.json").read_text())["version"]
        n_rel, n_major, breaking, deprecations, seen = 0, 0, [], 0, set()
        prev_major = None
        for version, entries in releases(log.read_text()):
            day = when.get(version, "")[:10]
            if not day or day < since:
                continue
            n_rel += 1
            major = version.split(".")[0] if not version.startswith("0.") else version.rsplit(".", 1)[0]
            if prev_major is not None and major != prev_major:
                n_major += 1
            prev_major = major
            for sha, text in entries:
                if sha in seen:
                    continue
                seen.add(sha)
                if BREAKING.search(text):
                    breaking.append({"version": version, "date": day, "commit": sha,
                                     "text": text[:160]})
                elif "deprecat" in text.lower():
                    deprecations += 1
        rows.append({"package": f"@backstage/{pkg}", "latest": latest, "contract": contract,
                     "layer": layer, "stableReleases": n_rel, "lineChanges": n_major,
                     "breaking": len(breaking), "deprecations": deprecations,
                     "examples": breaking[:3]})
    rows.sort(key=lambda r: (-r["breaking"], r["package"]))
    by_layer = {}
    for r in rows:
        agg = by_layer.setdefault(r["layer"], {"packages": 0, "breaking": 0, "releases": 0})
        agg["packages"] += 1
        agg["breaking"] += r["breaking"]
        agg["releases"] += r["stableReleases"]
    dest.write_text(json.dumps({"since": since, "packages": rows, "byLayer": by_layer}, indent=2)
                    + "\n")
    print(f"{'package':42} {'latest':>8} {'rel':>4} {'brk':>4} {'depr':>5}  layer")
    for r in rows:
        print(f"{r['package']:42} {r['latest']:>8} {r['stableReleases']:>4} {r['breaking']:>4} "
              f"{r['deprecations']:>5}  {r['layer']}")
    print(json.dumps(by_layer))


if __name__ == "__main__":
    main()
