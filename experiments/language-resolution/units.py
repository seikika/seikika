"""Unit discovery from ecosystem manifests: the prototype for experiment E2.

A unit is a directory that a manifest makes a project: a Cargo package, an npm package, a Python
project, a Go module, a Bazel package, a Helm chart, a Terraform module. Adapters read only
tracked files, so a unit exists exactly when its manifest is committed. Each unit says whether
its ecosystem's workspace declares it (`member`), so fixtures and test data can be told apart
from real projects.

`ADAPTERS` is data on purpose: an operator adds an ecosystem the way `extra` adds two here,
Seikika's own standard packages and agent plugins.
"""

from __future__ import annotations

import fnmatch
import json
import re
import tomllib
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

import yaml


@dataclass
class Unit:
    ecosystem: str
    path: str  # the directory, "." for the root
    manifest: str
    name: str | None
    member: (
        bool | None
    )  # declared by its ecosystem's workspace; None where no workspace applies
    root: bool = False  # a workspace root only (pnpm-workspace.yaml or `workspaces`), not a project


def _toml(path: Path) -> dict:
    try:
        return tomllib.loads(path.read_text())
    except (OSError, tomllib.TOMLDecodeError, UnicodeDecodeError):
        return {}


def _json(path: Path) -> dict:
    try:
        value = json.loads(path.read_text())
        return value if isinstance(value, dict) else {}
    except (OSError, json.JSONDecodeError, UnicodeDecodeError):
        return {}


def _yaml(path: Path) -> dict:
    try:
        value = yaml.safe_load(path.read_text())
        return value if isinstance(value, dict) else {}
    except (OSError, yaml.YAMLError, UnicodeDecodeError):
        return {}


def _matches(path: str, globs: list[str], base: str = ".") -> bool:
    rel = (
        path
        if base == "."
        else (path[len(base) + 1 :] if path.startswith(base + "/") else None)
    )
    if rel is None:
        return False
    return any(fnmatch.fnmatchcase(rel, g.rstrip("/")) for g in globs)


def cargo(root: Path, manifests: list[str]) -> list[Unit]:
    docs = {m: _toml(root / m) for m in manifests}
    members: list[tuple[str, list[str], list[str]]] = []
    for m, d in docs.items():
        ws = d.get("workspace")
        if isinstance(ws, dict):
            base = str(PurePosixPath(m).parent)
            members.append((base, ws.get("members", []), ws.get("exclude", [])))
    out = []
    for m, d in docs.items():
        pkg = d.get("package")
        if not isinstance(pkg, dict):
            continue
        path = str(PurePosixPath(m).parent)
        member = any(
            path == base
            or (_matches(path, inc, base) and not _matches(path, exc, base))
            for base, inc, exc in members
        )
        out.append(Unit("cargo", path, m, pkg.get("name"), member))
    return out


def npm(root: Path, manifests: list[str], tracked: set[str]) -> list[Unit]:
    workspaces: list[tuple[str, list[str]]] = []
    for w in sorted(p for p in tracked if p.endswith("pnpm-workspace.yaml")):
        workspaces.append(
            (str(PurePosixPath(w).parent), _yaml(root / w).get("packages", []) or [])
        )
    docs = {m: _json(root / m) for m in manifests}
    for m, d in docs.items():
        ws = d.get("workspaces")
        globs = ws.get("packages", []) if isinstance(ws, dict) else ws
        if isinstance(globs, list):
            workspaces.append((str(PurePosixPath(m).parent), globs))
    out = []
    for m, d in docs.items():
        path = str(PurePosixPath(m).parent)
        member = any(
            path == base or _matches(path, globs, base) for base, globs in workspaces
        )
        root = any(path == base for base, _ in workspaces)
        out.append(
            Unit("npm", path, m, d.get("name"), member if workspaces else None, root)
        )
    return out


def python(root: Path, manifests: list[str]) -> list[Unit]:
    out = []
    for m in manifests:
        d = _toml(root / m)
        name = (d.get("project") or {}).get("name") or (
            (d.get("tool") or {}).get("poetry") or {}
        ).get("name")
        uv = ((d.get("tool") or {}).get("uv") or {}).get("workspace")
        out.append(
            Unit("python", str(PurePosixPath(m).parent), m, name, True if uv else None)
        )
    return out


def go(root: Path, manifests: list[str]) -> list[Unit]:
    out = []
    for m in manifests:
        try:
            first = re.search(r"^module\s+(\S+)", (root / m).read_text(), re.M)
        except OSError:
            first = None
        out.append(
            Unit(
                "go",
                str(PurePosixPath(m).parent),
                m,
                first.group(1) if first else None,
                None,
            )
        )
    return out


def by_manifest(ecosystem: str, manifests: list[str], depth: int = 1) -> list[Unit]:
    """Units named by a manifest `depth` directories below the unit (`.seikika/seikika.yaml` is 2)."""
    out = []
    for m in manifests:
        unit = PurePosixPath(m)
        for _ in range(depth):
            unit = unit.parent
        out.append(Unit(ecosystem, str(unit), m, unit.name or None, None))
    return out


ADAPTERS = {
    "cargo": "Cargo.toml",
    "npm": "package.json",
    "python": "pyproject.toml",
    "go": "go.mod",
    "bazel": ("BUILD", "BUILD.bazel"),
    "helm": "Chart.yaml",
    "terraform": "*.tf",
}


def discover(
    root: Path, tracked: list[str], extra: dict[str, str] | None = None
) -> list[Unit]:
    """Every unit in a checkout. `extra` maps an operator's ecosystem name to its manifest name."""
    tset = set(tracked)
    names: dict[str, list[str]] = {}
    for p in tracked:
        names.setdefault(PurePosixPath(p).name, []).append(p)

    def files(pattern) -> list[str]:
        pats = pattern if isinstance(pattern, tuple) else (pattern,)
        return sorted(
            p
            for pat in pats
            for n, ps in names.items()
            if fnmatch.fnmatchcase(n, pat)
            for p in ps
        )

    units = cargo(root, files("Cargo.toml"))
    units += npm(root, files("package.json"), tset)
    units += python(root, files("pyproject.toml"))
    units += go(root, files("go.mod"))
    units += by_manifest("bazel", files(("BUILD", "BUILD.bazel")))
    units += by_manifest("helm", files("Chart.yaml"))
    tf_dirs = sorted({str(PurePosixPath(p).parent) for p in files("*.tf")})
    units += [Unit("terraform", d, d, PurePosixPath(d).name, None) for d in tf_dirs]
    for eco, manifest in (extra or {}).items():
        if "/" in manifest:  # a path suffix, such as .seikika/seikika.yaml
            hits = sorted(
                p for p in tracked if p == manifest or p.endswith("/" + manifest)
            )
            units += by_manifest(eco, hits, depth=manifest.count("/") + 1)
        else:
            units += by_manifest(eco, files(manifest))
    units.append(Unit("repository", ".", ".", root.name, None))
    return units


def projects(path: str, units: list[Unit]) -> list[Unit]:
    """The project units containing a path, innermost first: no workspace roots, no repository."""
    return [
        u for u in owners(path, units) if u.ecosystem != "repository" and not u.root
    ]


def owners(path: str, units: list[Unit]) -> list[Unit]:
    """The units containing a path, innermost first."""
    found = [
        u
        for u in units
        if u.path == "." or path == u.path or path.startswith(u.path + "/")
    ]
    return sorted(found, key=lambda u: 0 if u.path == "." else -len(u.path.split("/")))
