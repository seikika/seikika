"""Replay seeded single-check faults in an isolated archive of the Gold portal."""

import argparse
import shutil
from concurrent.futures import ThreadPoolExecutor
import json
import re
import subprocess
import tempfile
import time
from pathlib import Path

import yaml

from grade import grade

HERE = Path(__file__).resolve().parent
REV = "e13104f46f2c00ed4e223058ad7bb45b24be0573"
ATOM = r"entity\.(\w+)(?:\.size\(\))?(?: (?:<=|>=|==|!=|<|>) (?:\d+|'\w+'))?"


def mutations(expr):
    number = re.fullmatch(r"(entity\.\w+) (<=|>=|==|<|>) (\d+)", expr)
    if number:
        field, op, value = number.groups()
        if op == "==":
            value = int(value) + 1
        toggle = {"<=": "<", "<": "<=", ">=": ">", ">": ">=", "==": "=="}
        yield "edge", f"{field} {toggle[op]} {value}"
    pair = re.fullmatch(f"({ATOM}) (&&|[|][|]) ({ATOM})", expr)
    if pair and pair[2] != pair[5]:
        yield "drop-left", pair[4]
        yield "drop-right", pair[1]


def fields(node):
    return {k.value: v for k, v in node.value}


def sources(root):
    portal = root / ".seikika"
    for file in sorted((portal / "standards").glob("*.yaml")):
        yield file, {}
    for inc in yaml.safe_load((portal / "seikika.yaml").read_text())["include"]:
        if isinstance(inc, dict) and "package" in inc:
            folder = (portal / inc["package"]).resolve() / "fragments"
            for file in sorted(folder.glob("*.yaml")):
                yield file, inc.get("with", {})


def plan(root):
    results = json.loads((root / ".seikika/results.json").read_text())
    gold = {
        k.split("/")[1]
        for k, v in results["results"]["meta-scorecard"].items()
        if k.startswith("scorecard:seikika/") and v["level"] == "gold"
    }
    records = subprocess.check_output(
        ["seikika", "describe", "portal", ".seikika"], cwd=root
    )
    rules = {
        (r["scorecard"], r["name"]): r
        for row in map(json.loads, records.splitlines())
        if row["kind"] == "rule"
        for r in [row["data"]]
    }
    controls, changes = set(), {}
    for file, params in sources(root):
        source = file.read_text()
        cards = fields(yaml.compose(source, Loader=yaml.CSafeLoader)).get("scorecards")
        for node in cards.value if cards else []:
            card = fields(node)
            name = re.sub(
                r"\$\{param:(\w+)\}", lambda m: params[m[1]], card["name"].value
            )
            if name not in gold:
                continue
            for item in card["rules"].value:
                rule = fields(item)
                label = rule["name"].value
                data = rules[name, label]
                check = rule["check"]
                expr = data["definition"]["check"].strip()
                edits = list(mutations(expr))
                if name not in controls and {"pass", "fail"} <= set(
                    data["testedOutcomes"]
                ):
                    edits.insert(0, ("invert", f"!({check.value.strip()})"))
                    controls.add(name)
                for kind, replacement in edits:
                    key = (file, check.start_mark.index, kind)
                    end = check.end_mark.index
                    patch = (
                        source[: key[1]]
                        + json.dumps(replacement)
                        + source[end:].lstrip(" ")
                    )
                    if source[key[1]] in "|>":
                        patch = (
                            source[: key[1]]
                            + json.dumps(replacement)
                            + "\n"
                            + source[source.rfind("\n", 0, end) + 1 :]
                        )
                    changes.setdefault(
                        key,
                        (
                            dict(
                                cards=[],
                                rule=label,
                                edit=kind,
                                original=expr,
                                mutant=replacement,
                            ),
                            patch,
                        ),
                    )[0]["cards"].append(name)
    if controls != gold or len(gold) != 82:
        raise ValueError(gold - controls)
    return changes


def test(root, portal=".seikika"):
    p = subprocess.run(
        ["seikika", "test", portal, "--format", "json"],
        cwd=root,
        capture_output=True,
        timeout=90,
    )
    if p.returncode not in (0, 1) or not p.stdout:
        raise ValueError(p.stderr.decode()[-800:])
    return p.returncode, json.loads(p.stdout)


def baseline(root):
    code, report = test(root)
    roster = [(r["file"], r["name"]) for r in report["results"]]
    if (
        grade(roster, refs=[], cards=[], code=code, report=report)["status"]
        != "survived"
    ):
        raise ValueError("broken baseline")
    expressions = {}
    for file in set(f for f, _ in roster):
        for case in yaml.safe_load((root / ".seikika" / file).read_text())["assert"]:
            expressions[file, case["name"]] = case["expect"]
    refs = [
        set(re.findall(r"""score\(\s*['"]([\w-]+)['"]""", expressions[k]))
        for k in roster
    ]
    return roster, refs


def archive_portal(root):
    archive = root / "portal.tar"
    with archive.open("wb") as f:
        subprocess.run(
            [
                "git",
                "archive",
                REV,
                ".seikika",
                "packages",
                "examples",
                "docs/decisions",
                "crates/seikika-connector-tokei/Cargo.toml",
            ],
            stdout=f,
            check=True,
        )
    subprocess.run(["tar", "-xf", archive], cwd=root, check=True)


def run(root, out, witnesses):
    archive_portal(root)
    if witnesses:
        portal = root / ".seikika"
        source = HERE.parents[1] / ".seikika"
        shutil.copytree(source / "fixture-sets/mixed", portal / "fixture-sets/mixed")
        with (portal / "seikika.yaml").open("a") as manifest:
            for name in ("outcomes", "mixed"):
                path = f"tests/{name}.test.yaml"
                shutil.copyfile(source / path, portal / path)
                manifest.write(f"  - {path}\n")
    start = time.monotonic()
    roster, refs = baseline(root)
    changes = plan(root)
    print(len(changes), len(roster), flush=True)
    output = dict(
        version=subprocess.check_output(["seikika", "--version"], text=True).strip(),
        revision=REV,
        assertions=roster,
        results=[],
    )

    def execute(change):
        (file, _, _), (row, patch) = change
        with tempfile.TemporaryDirectory() as copy:
            sandbox = Path(copy)
            shutil.copytree(
                root,
                sandbox,
                dirs_exist_ok=True,
                ignore=shutil.ignore_patterns("portal.tar"),
            )
            (sandbox / file.relative_to(root)).write_text(patch)
            try:
                row.update(grade(roster, refs, row["cards"], *test(sandbox)))
            except (ValueError, subprocess.TimeoutExpired) as error:
                row.update(status="invalid", error=str(error))
            return row

    with ThreadPoolExecutor(max_workers=3) as pool:
        for row in pool.map(execute, changes.items()):
            print(row["status"], row["cards"], row["rule"], row["edit"], flush=True)
            output["results"].append(row)
            out.write_text(json.dumps(output, indent=2) + "\n")
    if baseline(root) != (roster, refs):
        raise ValueError("roster changed")
    output["seconds"] = round(time.monotonic() - start, 2)
    out.write_text(json.dumps(output, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    parser.add_argument("--witnesses", action="store_true")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        run(Path(temp), args.output, args.witnesses)
