"""Validate native package graphs against Cargo.lock in a disposable offline scan."""

from collections import defaultdict
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile
import tomllib
from urllib.parse import quote
from unittest.mock import patch

from fixtures import ROOT

R = runpy.run_path(str(ROOT / "integrations/cloud/refresh.py"))
check = R["check"]


def expected(lock):
    rows = tomllib.loads(lock.read_text())["package"]
    by_name = defaultdict(list)
    for row in rows:
        by_name[row["name"]].append(row["version"])

    def purl(name, version):
        return f"pkg:cargo/{name}@{quote(version)}"

    nodes = set()
    links = set()
    for row in rows:
        source = purl(row["name"], row["version"])
        nodes.add(source)
        for value in row.get("dependencies", []):
            name, *versions = value.split()
            (version,) = versions or by_name[name]
            links.add((source, "dependencies", purl(name, version)))
    return nodes, links


def run(folder):
    source = folder / "trial"
    source.mkdir()
    shutil.copyfile(ROOT / "Cargo.lock", source / "Cargo.lock")
    nodes, links = expected(source / "Cargo.lock")
    plan = dict(provider="software", scopes={})
    tools = {
        "syft": ["syft", "dir:" + str(source), "-o", "syft-json"],
        "trivy": [
            "trivy",
            "fs",
            "--scanners",
            "license",
            "--offline-scan",
            "--skip-db-update",
            "--skip-check-update",
            "--skip-version-check",
            "--list-all-pkgs",
            "--format",
            "json",
            "--cache-dir",
            str(folder / "cache"),
            str(source),
        ],
    }
    for name, command in tools.items():
        env = dict(
            HOME=str(folder),
            XDG_CACHE_HOME=str(folder / "cache"),
            PATH=os.environ["PATH"],
            SYFT_CHECK_FOR_APP_UPDATE="false",
        )
        with (folder / (name + ".json")).open("wb") as stream:
            subprocess.run(
                command, cwd=folder, check=True, env=env, stdout=stream, timeout=120
            )
        plan["scopes"][name] = dict(
            options=dict(format=name, source=str(source)),
            minimum=dict(components=len(nodes), links=len(links)),
            owners={k: "group:trial" for k in nodes},
        )
    with (
        patch.dict(os.environ, SEIKIKA_SOFTWARE_DIR=str(folder)),
        R["store"](folder / "state") as db,
    ):
        outcome = R["publish"](db, {"software": plan})
        check(
            outcome["status"] == "published" and not outcome["findings"],
            "incomplete graph",
        )
        item = R["latest"](db)[1]
        for name, raw in item["snapshots"]["software"]["scopes"].items():
            check(
                {r["uid"] for r in raw["components"]} == nodes,
                "package mismatch: " + name,
            )
            check(
                {tuple(link) for link in raw["links"]} == links,
                "dependency mismatch: " + name,
            )
        return dict(
            tools=sorted(tools),
            packagesPerTool=len(nodes),
            directEdgesPerTool=len(links),
            scored=len(item["report"]["scores"]["software-graph"]),
        )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        print(json.dumps(run(Path(tmp)), indent=2))
