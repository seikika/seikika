"""Plan independent npm package releases alongside a portable lockstep release."""

import copy
import json
import re
from pathlib import Path

RANK = {"patch": 1, "minor": 2, "major": 3}
NUMBER = r"(?:0|[1-9][0-9]*)"
VERSION = rf"{NUMBER}\.{NUMBER}\.{NUMBER}"
DEPENDENCIES = (
    "dependencies",
    "optionalDependencies",
    "peerDependencies",
    "devDependencies",
)


def components(version):
    if not isinstance(version, str) or not re.fullmatch(VERSION, version):
        raise ValueError(f"expected a stable X.Y.Z version, got {version!r}")
    return tuple(map(int, version.split(".")))


def bump_semver(version, kind):
    major, minor, patch = components(version)
    if kind == "major":
        return f"{major + 1}.0.0"
    if kind == "minor":
        return f"{major}.{minor + 1}.0"
    return f"{major}.{minor}.{patch + 1}"


def read_manifest(path):
    data = json.loads(path.read_text(encoding="utf-8"))
    if (
        path.name != "package.json"
        or not isinstance(data.get("name"), str)
        or not data["name"]
    ):
        raise ValueError(f"expected a named package.json at {path}")
    return data


def accepts(prefix, base, version):
    if prefix == "":
        return base == version
    if prefix == "~":
        return base <= version and base[:2] == version[:2]
    # Caret retains the first nonzero component (including 0.0.x).
    keep = 1 if base[0] else 2 if base[1] else 3
    return base <= version and base[:keep] == version[:keep]


def internal_range(spec, old, new, pnpm):
    """Return the source range and whether the old published range excludes new."""
    if pnpm:
        if spec not in ("workspace:*", "workspace:^", "workspace:~"):
            raise ValueError(
                f"pnpm internal dependency needs workspace:*, workspace:^ or workspace:~: {spec!r}"
            )
        prefix = spec.removeprefix("workspace:").replace("*", "")
        return spec, not accepts(prefix, components(old), components(new))
    match = re.fullmatch(rf"([~^]?)({VERSION})", spec)
    if not match:
        raise ValueError(f"unsupported internal npm range: {spec!r}")
    prefix, lower = match.groups()
    if not accepts(prefix, components(lower), components(old)):
        raise ValueError(f"{spec!r} does not include current workspace version {old}")
    changed = not accepts(prefix, components(lower), components(new))
    return (prefix + new if changed else spec), changed


def package_lock_edit(root, paths, originals, updated):
    """Keep npm v3 linked workspace entries in sync; preserve external resolutions."""
    path = root / "package-lock.json"
    lock = json.loads(path.read_text(encoding="utf-8"))
    if lock.get("lockfileVersion") != 3:
        raise ValueError("expected npm package-lock.json v3")
    entries = lock["packages"]
    for name, original in originals.items():
        manifest = updated.get(name, original)
        rel = paths[name].parent.relative_to(root).as_posix()
        key = "" if rel == "." else rel
        entry = entries.get(key, {})
        if entry.get("name", name) != name or (
            not key and lock.get("version") != original["version"]
        ):
            raise ValueError(f"stale package-lock.json identity for {name}")
        if key:
            link = entries.get("node_modules/" + name, {})
            if not link.get("link") or link.get("resolved") != key:
                raise ValueError(f"missing npm workspace link for {name} -> {key}")
        for field in ("version", *DEPENDENCIES):
            old = original.get(field)
            if old != entry.get(field):
                raise ValueError(f"stale package-lock.json for {name} {field}")
            if field in manifest:
                entry[field] = manifest[field]
        if not key:
            lock["version"] = manifest["version"]
    # An unregistered importer can use the new version only if its range permits it.
    registered = {p.parent for p in paths.values()}
    for key, entry in entries.items():
        if "node_modules" in Path(key).parts or root / key in registered:
            continue
        for field in DEPENDENCIES:
            for dep, spec in entry.get(field, {}).items():
                if dep in updated:
                    _, changed = internal_range(
                        spec, originals[dep]["version"], updated[dep]["version"], False
                    )
                    if changed:
                        raise ValueError(
                            f"{key or '.'} {field}.{dep} needs a range update; align the unregistered importer first"
                        )
    return path, json.dumps(lock, ensure_ascii=False, indent=2) + "\n"


def plan_npm(root, registry, requested):
    paths = {
        name: root / entry["path"]
        for name, entry in registry.items()
        if entry["kind"] == "npm"
    }
    if not paths:
        return {}, {}
    originals = {name: read_manifest(path) for name, path in paths.items()}
    kinds = {}
    releases = {}
    for name, data in originals.items():
        if data["name"] != name or data.get("private"):
            raise ValueError(f"{paths[name]} must declare public package {name!r}")
        components(data["version"])
        if name in requested:
            kinds[name] = requested[name]
            releases[name] = bump_semver(data["version"], kinds[name])
    if not releases:
        return {}, {}
    pnpm = (root / "pnpm-lock.yaml").exists()
    npm = (root / "package-lock.json").exists()
    if (pnpm and npm) or any(
        (root / f).exists() for f in ("yarn.lock", "npm-shrinkwrap.json")
    ):
        raise ValueError("expected a single pnpm lockfile or npm package-lock.json v3")
    # Extend the graph until every published dependent can install the planned versions.
    pending = list(releases)
    updated = copy.deepcopy(originals)
    while pending:
        dep = pending.pop()
        for name, data in originals.items():
            for field in DEPENDENCIES:
                if dep not in data.get(field, {}):
                    continue
                spec, changed = internal_range(
                    data[field][dep], originals[dep]["version"], releases[dep], pnpm
                )
                if changed:
                    updated[name][field][dep] = spec
                    minimum = "major" if field == "peerDependencies" else "patch"
                    if RANK[minimum] > RANK.get(kinds.get(name), 0):
                        kinds[name] = minimum
                        releases[name] = bump_semver(data["version"], minimum)
                        pending.append(name)
    edits = {}
    for name, version in sorted(releases.items()):
        updated[name]["version"] = version
        path = paths[name]
        source = path.read_text(encoding="utf-8")
        # Keep hand-formatted manifests when only the version changes.
        candidate = re.sub(
            r'("version"\s*:\s*")' + re.escape(originals[name]["version"]) + '"',
            lambda m: m[1] + version + '"',
            source,
            count=1,
        )
        edits[path] = (
            candidate
            if json.loads(candidate) == updated[name]
            else json.dumps(updated[name], indent=2, ensure_ascii=False) + "\n"
        )
    if npm:
        path, content = package_lock_edit(
            root, paths, originals, {n: updated[n] for n in releases}
        )
        edits[path] = content
    return edits, releases
