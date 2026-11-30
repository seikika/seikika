#!/usr/bin/env python3
"""Apply Changesets-compatible files to Seikika native manifests (Option B).

Plans portable lockstep and independent npm manifest versions from
.changeset/*.md. Use --dry-run to validate the same edits without writing.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import sys
import tempfile
import tomllib
from datetime import date
from pathlib import Path
from typing import Any

from changeset_npm import RANK as BUMP_RANK, bump_semver, plan_npm, read_manifest

SKIP_NAMES = {"readme.md", "config.json", "config.schema.json"}
FRONTMATTER_RE = re.compile(r"\A---\s*\n(.*?)\n---\s*\n?(.*)\Z", re.S)
WORKSPACE_PACKAGE_RE = re.compile(
    r"^\[workspace\.package\][^\n]*\n(?P<body>.*?)(?=^[ \t]*\[|\Z)", re.M | re.S
)
VERSION_LINE_RE = re.compile(
    r"""^([ \t]*version[ \t]*=[ \t]*)(["'])([^"'\n]+)\2([ \t]*(?:#[^\n]*)?)$""", re.M
)
WORKSPACE_DEPS_RE = re.compile(
    r"^\[workspace\.dependencies\][^\n]*\n(?P<body>.*?)(?=^[ \t]*\[|\Z)", re.M | re.S
)
YAML_VERSION_RE = re.compile(r"^(version:[ \t]*)(\S+)(\s*)$", re.M)
YAML_NAME_RE = re.compile(r"^name:\s*[\"']?([^\"'#\s]+)[\"']?\s*(?:#.*)?$")


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def load_config(root: Path) -> dict:
    return json.loads((root / ".changeset" / "config.json").read_text(encoding="utf-8"))


def list_changeset_files(changeset_dir: Path) -> list[Path]:
    if not changeset_dir.is_dir():
        return []
    out: list[Path] = []
    for path in sorted(changeset_dir.iterdir()):
        if not path.is_file() or path.name.startswith("."):
            continue
        if path.name.lower() in SKIP_NAMES or path.suffix != ".md":
            continue
        out.append(path)
    return out


def scalar(value: str) -> str:
    token = value.strip()
    match = re.fullmatch(r"""(["'])([^\s"']+)\1|([^\s"']+)""", token)
    if not match:
        raise ValueError(f"invalid changeset scalar {token!r}")
    return match[2] or match[3]


def parse_frontmatter(text: str) -> tuple[dict[str, str], str]:
    m = FRONTMATTER_RE.match(text)
    if not m:
        raise ValueError("changeset missing YAML frontmatter")
    bumps: dict[str, str] = {}
    for line in m.group(1).splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        if ":" not in line:
            raise ValueError(f"invalid changeset entry {line!r}")
        key, val = line.split(":", 1)
        key = scalar(key)
        val = scalar(val)
        if val not in BUMP_RANK:
            raise ValueError(f"unknown bump {val!r} for {key!r}")
        if key in bumps:
            raise ValueError(f"duplicate changeset entry {key!r}")
        bumps[key] = val
    return bumps, m.group(2).strip()


def max_bump(bumps: list[str]) -> str:
    return max(bumps, key=lambda b: BUMP_RANK[b])


def read_cargo_workspace_version(cargo_toml: Path) -> str:
    data = tomllib.loads(cargo_toml.read_text(encoding="utf-8"))
    ver = data.get("workspace", {}).get("package", {}).get("version")
    if not ver:
        raise ValueError(f"no [workspace.package].version in {cargo_toml}")
    return ver


def cargo_workspace_edit(cargo_toml: Path, new_version: str) -> str:
    text = cargo_toml.read_text(encoding="utf-8")
    section = WORKSPACE_PACKAGE_RE.search(text)
    if not section:
        raise ValueError("missing [workspace.package]")
    body, count = VERSION_LINE_RE.subn(
        lambda m: m[1] + m[2] + new_version + m[2] + m[4], section["body"], count=1
    )
    if not count:
        raise ValueError("no editable version line in [workspace.package]")
    edited = text[: section.start("body")] + body + text[section.end("body") :]
    deps = tomllib.loads(text)["workspace"].get("dependencies", {})
    pins = {
        name
        for name, dep in deps.items()
        if isinstance(dep, dict)
        and dep.get("package", name).startswith("seikika-")
        and dep.get("path", "").startswith("crates/")
        and dep.get("version", "").startswith("=")
    }
    section = WORKSPACE_DEPS_RE.search(edited)
    if pins and section:
        body = section["body"]
        for name in pins:
            pattern = rf"""^([ \t]*{re.escape(name)}[ \t]*=[ \t]*\{{[^}}\n]*?\bversion[ \t]*=[ \t]*)(["'])=[^"'\n]+\2"""
            body = re.sub(
                pattern,
                lambda m: m[1] + m[2] + "=" + new_version + m[2],
                body,
                flags=re.M,
            )
        edited = edited[: section.start("body")] + body + edited[section.end("body") :]
    workspace = tomllib.loads(edited)["workspace"]
    if workspace["package"]["version"] != new_version:
        raise ValueError("Cargo workspace version did not match the release plan")
    for name in pins:
        if workspace["dependencies"][name]["version"] != "=" + new_version:
            raise ValueError(f"cannot update Cargo workspace dependency pin {name!r}")
    return edited


def yaml_edit(path: Path, new_version: str) -> str:
    text = path.read_text(encoding="utf-8")
    if not YAML_VERSION_RE.search(text):
        raise ValueError(f"no version: in {path}")
    return YAML_VERSION_RE.sub(rf"\g<1>{new_version}\g<3>", text, count=1)


def read_yaml_name(path: Path) -> str:
    """Return the top-level ``name:`` from a seikika-package.yaml (line scan)."""
    for line in path.read_text(encoding="utf-8").splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        m = YAML_NAME_RE.match(line)
        if m:
            return m.group(1)
    raise ValueError(f"no name: in {path}")


def expand_globs(root: Path, patterns: list[str]) -> list[Path]:
    """Expand include globs relative to *root*; return sorted unique files."""
    found: set[Path] = set()
    for pattern in patterns:
        for match in root.glob(pattern):
            if match.is_file():
                found.add(match.resolve())
    return sorted(found)


def logical_name_for_include(root: Path, kind: str, path: Path) -> str:
    """Map a discovered manifest path to the Changeset frontmatter name."""
    if kind == "seikika-package":
        name = read_yaml_name(path)
        # Prefer YAML name; dirname should match for live packages.
        return name
    if kind == "npm":
        return read_manifest(path)["name"]
    if kind == "action":
        rel = path.parent.resolve().relative_to(root.resolve())
        return str(rel).replace("\\", "/")
    raise ValueError(f"includes cannot discover kind {kind!r}")


def resolve_registry(root: Path, config: dict[str, Any]) -> dict[str, dict[str, Any]]:
    """Merge explicit ``registry`` entries with entries from ``includes`` globs.

    Explicit names win when both an include and ``registry`` define the same
    logical name (path must agree or we error). Discovered package names come
    from YAML ``name:``; actions are ``actions/<dirname>``.
    """
    registry: dict[str, dict[str, Any]] = {}
    for name, meta in (config.get("registry") or {}).items():
        if not isinstance(meta, dict):
            raise ValueError(f"registry[{name!r}] must be an object")
        entry = dict(meta)
        entry.setdefault("source", "explicit")
        registry[name] = entry

    for idx, spec in enumerate(config.get("includes") or []):
        if not isinstance(spec, dict):
            raise ValueError(f"includes[{idx}] must be an object")
        kind = spec.get("kind")
        globs = spec.get("globs")
        if not kind or not isinstance(globs, list) or not globs:
            raise ValueError(f"includes[{idx}] requires kind and non-empty globs list")
        if kind not in {"seikika-package", "action", "npm"}:
            raise ValueError(
                f"includes[{idx}]: kind must be npm, seikika-package or action, got {kind!r}"
            )
        for path in expand_globs(root, [str(g) for g in globs]):
            try:
                rel = str(path.resolve().relative_to(root.resolve())).replace("\\", "/")
            except ValueError as exc:
                raise ValueError(
                    f"include match {path} is outside repo root {root}"
                ) from exc
            name = logical_name_for_include(root, kind, path)
            entry: dict[str, Any] = {
                "kind": kind,
                "path": rel,
                "source": "include",
            }
            if "lockstepWith" in spec:
                entry["lockstepWith"] = spec["lockstepWith"]
            if name in registry:
                existing = registry[name]
                existing_path = str(existing.get("path", "")).replace("\\", "/")
                if existing_path and existing_path != rel:
                    raise ValueError(
                        f"registry name {name!r} conflict: explicit {existing_path!r} "
                        f"vs include {rel!r}"
                    )
                # Explicit wins; keep include path fill-in only if missing.
                if not existing_path:
                    existing["path"] = rel
                if "kind" not in existing:
                    existing["kind"] = kind
                continue
            registry[name] = entry
    for name, entry in registry.items():
        if entry.get("kind") not in {
            "npm",
            "seikika-package",
            "cargo-workspace",
            "plugin",
            "action",
        }:
            raise ValueError(f"{name}: unknown registry kind {entry.get('kind')!r}")
        path = (root / entry["path"]).resolve()
        if not path.is_relative_to(root) or not path.is_file():
            raise ValueError(f"{name}: expected a file in the checkout: {path}")
        entry["path"] = path.relative_to(root).as_posix()
    return registry


def changelog_edit(path: Path, new_version: str, entries: list[str]) -> str:
    today = date.today().isoformat()
    text = path.read_text(encoding="utf-8") if path.exists() else "# Changelog\n\n"
    bullets = "\n".join(f"- {e}" for e in entries) if entries else "- Release."
    section = f"## {new_version} — {today}\n\n{bullets}\n\n"
    heading = re.search(r"^## Unreleased[ \t]*$", text, re.M)
    if heading:
        return (
            text[: heading.end()]
            + "\n\n"
            + section.rstrip()
            + "\n"
            + text[heading.end() :]
        )
    if text.startswith("# "):
        title, _, rest = text.partition("\n")
        return title + "\n\n## Unreleased\n\n" + section + rest.lstrip("\n")
    return "# Changelog\n\n## Unreleased\n\n" + section + text


def commit_edits(root: Path, edits: dict[Path, str], consumed: list[Path]) -> None:
    """Prepare replacements on the checkout filesystem and undo a failed installation."""
    with tempfile.TemporaryDirectory(prefix=".release-", dir=root) as tmp:
        stage = Path(tmp)
        replacements = {}
        for index, (target, content) in enumerate(edits.items()):
            prepared = stage / f"new-{index}"
            prepared.write_text(content, encoding="utf-8")
            if target.exists():
                shutil.copymode(target, prepared)
            replacements[target] = prepared

        installed = []
        try:
            for index, target in enumerate([*edits, *consumed]):
                backup = None
                if target in consumed or target.exists():
                    backup = stage / f"old-{index}"
                    os.replace(target, backup)
                installed.append((target, backup))
                if target in replacements:
                    os.replace(replacements[target], target)
        except BaseException:
            for target, backup in reversed(installed):
                if backup is None:
                    target.unlink(missing_ok=True)
                else:
                    os.replace(backup, target)
            raise


def apply(root: Path, *, dry_run: bool = False) -> None:
    config = load_config(root)
    registry = resolve_registry(root, config)
    files = list_changeset_files(root / ".changeset")
    if not files:
        print("No pending changesets")
        return

    requested = {}
    notes: dict[str, list[str]] = {}
    portable_notes = []
    for path in files:
        try:
            bumps, body = parse_frontmatter(path.read_text(encoding="utf-8"))
            if not bumps:
                raise ValueError("empty frontmatter")
            unknown = sorted(set(bumps) - set(registry))
            if unknown:
                raise ValueError(
                    f"unknown package(s) {unknown}; known: {sorted(registry)}"
                )
        except ValueError as exc:
            raise ValueError(f"{path.name}: {exc}") from exc
        summary = body.splitlines()[:1]
        for name, kind in bumps.items():
            requested[name] = max_bump([requested.get(name, "patch"), kind])
            notes.setdefault(name, []).extend(summary)
        if any(registry[name]["kind"] != "npm" for name in bumps):
            portable_notes.extend(summary)

    edits, releases = plan_npm(root, registry, requested)
    portable = [
        kind for name, kind in requested.items() if registry[name]["kind"] != "npm"
    ]
    for name, version in sorted(releases.items()):
        path = (root / registry[name]["path"]).with_name("CHANGELOG.md")
        edits[path] = changelog_edit(
            path, version, notes.get(name) or ["Update internal dependencies."]
        )
        print(f"{name} -> {version}")
    if portable:
        if registry.get("seikika", {}).get("kind") != "cargo-workspace":
            raise ValueError("portable changes require seikika (cargo-workspace)")
        cargo = root / registry["seikika"]["path"]
        old = read_cargo_workspace_version(cargo)
        new = bump_semver(old, max_bump(portable))
        edits[cargo] = cargo_workspace_edit(cargo, new)
        changelog = root / config.get("changelog", "CHANGELOG.md")
        if changelog in edits:
            raise ValueError(f"portable and npm changelogs overlap: {changelog}")
        edits[changelog] = changelog_edit(changelog, new, portable_notes)
        for entry in registry.values():
            if entry["kind"] == "seikika-package":
                path = root / entry["path"]
                edits[path] = yaml_edit(path, new)
        print(f"seikika {old} -> {new}")
    inputs = {root / ".changeset" / "config.json", *files}
    for path in edits:
        if (
            not path.resolve().is_relative_to(root)
            or path.is_symlink()
            or path.resolve() in inputs
            or not path.parent.is_dir()
            or (path.exists() and not path.is_file())
        ):
            raise ValueError(f"invalid release output path: {path}")
        print(f"update {path.relative_to(root)}")
    for path in files:
        print(f"remove {path.relative_to(root)}")
    if not dry_run:
        commit_edits(root, edits, files)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root",
        type=Path,
        default=None,
        help="repo root (default: parent of scripts/)",
    )
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument(
        "--list-registry",
        action="store_true",
        help="print resolved registry (name -> kind path) and exit",
    )
    args = parser.parse_args(argv)
    root = args.root.resolve() if args.root else repo_root()
    if args.list_registry:
        config = load_config(root)
        registry = resolve_registry(root, config)
        for name in sorted(registry):
            meta = registry[name]
            print(
                f"{name}\t{meta.get('kind')}\t{meta.get('path')}\t{meta.get('source')}"
            )
        return 0
    apply(root, dry_run=args.dry_run)
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as exc:
        print(f"error: {exc}", file=sys.stderr)
        raise SystemExit(1) from exc
