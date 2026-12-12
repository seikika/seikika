"""Resolve the original working-tree rules from pinned sources. Needs PyYAML."""

import csv
import hashlib
from pathlib import Path
import sys

import yaml

base = Path(__file__).resolve().parent
repo = (
    Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else base.parent.parent / "seikika"
)
standards = (
    Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else base.parent / "standards"
)
mapping = Path(sys.argv[3]) if len(sys.argv) > 3 else standards / "migration.tsv"


def read_yaml(path):
    return yaml.safe_load((repo / path).read_text())


if not __debug__:
    raise RuntimeError("Validation needs assertions enabled")
portal = read_yaml(".seikika/seikika.yaml")
pins = {
    p: sha
    for sha, p in (
        line.split("  ", 1)
        for line in (standards / "sources.sha256").read_text().splitlines()
    )
}
for path, sha in pins.items():
    assert hashlib.sha256((repo / path).read_bytes()).hexdigest() == sha, path
for line in (standards / "context.sha256").read_text().splitlines():
    sha, path = line.split("  ", 1)
    assert hashlib.sha256((repo / path).read_bytes()).hexdigest() == sha, path
for glob in [
    ".seikika/standards/*.yaml",
    ".seikika/guards/*.yaml",
    ".seikika/sdlc/stages/*.yaml",
]:
    assert not {str(p.relative_to(repo)) for p in repo.glob(glob)} - pins.keys()
bindings = {}
for entry in portal["include"]:
    if not isinstance(entry, dict):
        continue
    package = Path(entry["package"]).name
    manifest = read_yaml("packages/" + package + "/seikika-package.yaml")
    params = {
        k: v["default"]
        for k, v in manifest.get("parameters", {}).items()
        if "default" in v
    }
    bindings.setdefault(package, []).append(params | entry["with"])
    for glob in manifest["fragments"]:
        for path in (repo / "packages" / package).glob(glob):
            if set(yaml.safe_load(path.read_text())) & {
                "scorecards",
                "campaigns",
                "rubrics",
                "tracks",
            }:
                assert str(path.relative_to(repo)) in pins, path
items = {}


def add(section, group, item, description, level="-"):
    key = (path, section, group, item, level)
    assert key not in items, key
    items[key] = " ".join(str(description).split())


for path in pins:
    if path == "AGENTS.md":
        lines = (repo / path).read_text().splitlines()
        for desc, first, last in [
            ("branching", 152, 154),
            ("permissions", 155, 158),
            ("commit", 159, 161),
            ("benchmarks", 162, 168),
            ("generated", 169, 181),
            ("friction", 182, 189),
            ("assessments", 190, 193),
            ("yaml", 194, 198),
            ("decisions", 199, 202),
            ("sources", 203, 207),
            ("estimates", 208, 208),
            ("runnable-examples", 209, 215),
            ("writing", 218, 220),
            ("tools", 221, 229),
            ("simple-deployment", 235, 236),
            ("agent-sdlc", 237, 242),
            ("replaceable-components", 243, 244),
        ]:
            add(
                "instructions",
                "maintainer",
                desc,
                "L%d–%d " % (first, last) + " ".join(lines[first - 1 : last]),
            )
        continue
    d = read_yaml(path)
    if isinstance(d, list):
        for x in d:
            add("contracts", "testing", x["id"], x["contract"])
        continue
    if path == ".seikika/seikika.yaml":
        for k, profile in d["languages"]["profiles"].items():
            add(
                "profiles",
                "languages",
                k,
                ",".join(t["tool"] for t in profile.get("tools", [])) or profile,
            )
        for p in bindings["openssf-scorecard"]:
            for cmd in p["command"]:
                if cmd.startswith("--checks="):
                    for k in cmd.split("=")[1].split(","):
                        add("checks", p["name"], k, "OpenSSF " + k + " score 10")
    for x in d.get("records", []):
        if "decision" in x:
            add("guards", x["decision"], x["id"], x["statement"])
        else:
            add("stages", x["layer"], x["id"], x["exitCriterion"])
    for x in d.get("waivers", []):
        add(
            "waivers",
            x["scorecard"],
            x["entity"].split(":")[-1] + "/" + x["rule"],
            x["reason"],
        )
    for x in d.get("clauses", []):
        add("clauses", d["package"], x["id"], x["must"])
    for opts in bindings.get(
        path.split("/")[1] if path.startswith("packages/") else "", [{}]
    ):

        def bind(text):
            for key, value in opts.items():
                text = text.replace("${param:" + key + "}", str(value))
            return text

        for section in ["campaigns", "tracks"]:
            for x in d.get(section, []):
                add(section, "maintainers", bind(x["name"]), bind(x["description"]))
        for section, rule in [("scorecards", "rules"), ("rubrics", "criteria")]:
            for g in d.get(section, []):
                for x in g[rule]:
                    add(
                        section,
                        bind(g["name"]),
                        x["name"],
                        bind(str(x.get("check", x.get("question")))),
                        x.get("level", "-"),
                    )
with mapping.open() as f:
    header, *rows = list(csv.reader(f, delimiter="\t"))
    assert (
        header == "source section group item level disposition target_or_reason".split()
    )
    clauses = {
        r["clause"]
        for r in csv.DictReader(
            (standards / "inventory.tsv").read_text().splitlines(), delimiter="\t"
        )
    }
    for n, row in enumerate(rows, 2):
        assert len(row) == 7 and all(row), n
        if row[5] == "adapted":
            assert set(row[6].split("+")) <= clauses, (n, row[6])
        else:
            assert row[5] == "retired", (n, row[5])
            assert row[6] in set(
                "comparison portal connector kinds levels cel skills site language deployment workflow schema parameters oci runner compiler mutation cache discovery obsolete assessment journal".split()
            ), (n, row[6])
    keys = [tuple(row[:5]) for row in rows]
    assert len(set(keys)) == len(keys)
    print(
        len(pins),
        "digests matched,",
        len(rows),
        "migration rows,",
        len(items),
        "items reconstructed",
    )
    for key in set(items) - set(keys):
        print("MISSING", key)
    for key in set(keys) - set(items):
        print("UNEXPECTED", key)
    if set(keys) != set(items):
        sys.exit(1)
