"""Reconcile the two portal runs and the supplemental package panel."""

import json
import re
import subprocess
from collections import Counter
from functools import lru_cache

import yaml

from run import HERE, REV

# See RESULTS.md for collector invariants. Neither edit gets any detection credit.
EQUIVALENT = {
    ("maintainer-plugin", "mcp-declared", "drop-left"),
    ("meta-connector", "has-fixtures", "drop-left"),
}


def key(row):
    return (row["cards"][0], row["rule"], row["edit"])


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def load(name):
    data = json.loads((HERE / f"{name}.json").read_text())
    require(data["revision"] == REV and data["seconds"] > 0, f"incomplete {name}")
    rows = {key(r): r for r in data["results"]}
    require(len(rows) == len(data["results"]), "duplicate mutation")
    return data, rows


@lru_cache
def cases(path):
    raw = subprocess.check_output(["git", "show", f"{REV}:{path}"])
    return {case["name"]: case["expect"] for case in yaml.safe_load(raw)["assert"]}


def package_witness(row, assertions):
    # Apply the same card-specific requirement as in the root portal.
    package = row["package"]
    for i, error in row["failures"].items():
        file, name = assertions[package][int(i)]
        expr = cases(f"packages/{package}/tests/{file}")[name]
        if error == "evaluated to Bool(false)" and row["cards"][0] in re.findall(
            r"""score\(\s*['"]([\w-]+)['"]""", expr
        ):
            return True
    return False


def compare():
    old, before = load("before")
    new, after = load("after")
    panel, packages = load("packages")
    n = len(old["assertions"])
    require(old["version"] == new["version"], "CLI changed")
    # The CLI groups assertions by fixture set, interleaving new suites.
    additions = {"tests/outcomes.test.yaml", "tests/mixed.test.yaml"}
    added = {i for i, (file, _) in enumerate(new["assertions"]) if file in additions}
    retained = [a for i, a in enumerate(new["assertions"]) if i not in added]
    require(
        n == 357 and retained == old["assertions"] and len(added) == 33,
        "changed assertions",
    )
    require(len(before) == 166 and before.keys() == after.keys(), "changed roster")
    require(
        len(packages) == 55 and packages.keys() <= before.keys(),
        "package panel mismatch",
    )
    rescued = {}
    counts = Counter()
    for k, row in before.items():
        other = after[k]
        for candidate in [other, packages.get(k, row)]:
            require(
                all(row[f] == candidate[f] for f in ("original", "mutant", "cards")), k
            )
        family = "condition" if k[2].startswith("drop") else k[2]
        start = row["status"]
        end = other["status"]
        if k in EQUIVALENT:
            require(
                start == end == "survived" and not packages.get(k, {}).get("failures"),
                k,
            )
            counts[family, "equivalent"] += 1
            continue
        if start == "killed":
            require(end == "killed", k)
            counts[family, "root"] += 1
        elif k in packages and package_witness(packages[k], panel["assertions"]):
            counts[family, "package"] += 1
        elif end == "killed" and any(i in added for i in other["hits"][k[0]]):
            counts[
                family, "rescued" if start == "survived" else "previously errored"
            ] += 1
            if start == "survived":
                rescued[k] = [
                    new["assertions"][i][1] for i in other["hits"][k[0]] if i in added
                ]
        else:
            counts[family, "unresolved"] += 1
            print("unresolved", k, start, end)
    for group, count in sorted(counts.items()):
        print(*group, count)
    cards = {k[0] for k in rescued}
    print(len(rescued), "newly detected across", len(cards), "cards")
    for k, v in sorted(rescued.items()):
        print(*k, "=>", *v)
    print("seconds", old["seconds"], new["seconds"], panel["seconds"])


if __name__ == "__main__":
    compare()
