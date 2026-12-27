"""Freeze prospective profiles, then challenge identical copies with a new seed."""

from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from itertools import product
import hashlib
import json
import random
import runpy
import shutil
import subprocess
import sys
import tempfile
import yaml

HERE = Path(__file__).resolve().parent
lib = runpy.run_path(str(HERE.parent / "assurance-signals/run.py"))
prior = lib["prior"]
old = lib["old"]
cards = {"file-size": "within-limit", "pattern-count": "no-matches"}
manifest = lib["MANIFEST"]
replace = lib["replace"]
profiles = ["".join(p) for p in product("HF", "WE", "SG", "AD")]


def install(base, repo, sources):
    prior["prepare"](base, repo, sources)
    prior["command"](
        base,
        "seikika",
        "vendor",
        HERE.parents[1] / "packages/pattern-count",
        "--portal",
        ".seikika",
    )
    replace(
        base / manifest,
        "name: acme,",
        "name: acme, expectedInventories: {file-size: size.json, pattern-count: pattern.json},",
    )
    replace(
        base / manifest,
        "tests: [standards.test.yaml]",
        """  - package: packages/pattern-count
    with: {pattern: PROBE_MARK, files: ["**/*"], exclude: [".seikika/**", ".git/**", "generated/**"]}
tests: [standards.test.yaml]""",
    )
    return old["tracked"](base, prior["REPOS"][repo])


def configure(root, files, key):
    portal = root / ".seikika"
    edge = key[1] == "E"
    for card, short in zip(cards, ["size", "pattern"], strict=True):
        roster = files if key[0] == "F" else files[::2]
        (portal / (short + ".json")).write_text(
            json.dumps(dict(subjects=[card + ":" + p for p in roster]))
        )
    tests = {"name": "resilience", "assert": []}
    for card, rule in cards.items():
        records = []
        for i, state in enumerate(["pass", "fail"]):
            path = ["src/ok.rs", "src/bad.rs"][i]
            if card == "file-size":
                data = dict(lines=([500, 501] if edge else [200, 800])[i])
            else:
                n = i * (1 if edge else 7)
                data = dict(
                    counts=dict(match=n), matchLines=dict(match=list(range(1, n + 1)))
                )
            records.append(
                dict(
                    type="record",
                    kind="file",
                    externalId="file:" + path,
                    data=dict(path=path, **data),
                )
            )
            tests["assert"].append(
                dict(
                    name=card + " " + state,
                    expect=f"score('{card}', '{card}:{path}').rules['{rule}'] == '{state}'",
                )
            )
        (portal / "fixtures" / (card + ".ndjson")).write_text(
            "".join(json.dumps(r) + "\n" for r in records)
        )
    (portal / "standards.test.yaml").write_text(yaml.safe_dump(tests))
    prior["review"](root, "gold" if key[2] == "G" else "silver")


def report(root):
    p = subprocess.run(
        ["seikika", "report", ".seikika", "-o", "json"],
        cwd=root,
        text=True,
        capture_output=True,
        timeout=180,
    )
    assert p.returncode in (0, 1), p.stderr
    d = json.loads(p.stdout)
    assert not d["skippedConnectors"] and not d["fixtures"]
    assert p.returncode == int(
        any(d["coverage"][c]["status"] == "incomplete" for c in cards)
    )
    return d


def suite(root):
    p = subprocess.run(
        ["seikika", "test", ".seikika"],
        cwd=root,
        text=True,
        capture_output=True,
        timeout=120,
    )
    lines = p.stdout.splitlines()
    assert len(lines) == 5 and p.returncode in [0, 1], (lines, p.stderr)
    failed = []
    for line in lines[:-1]:
        if line.startswith("FAIL  resilience: ") and "Bool(false)" in line:
            failed.append(line.split(": ")[1].split("  ")[0])
        else:
            assert line.startswith("PASS  resilience: "), line
    assert (
        p.returncode == int(bool(failed))
        and lines[-1] == f"{4 - len(failed)} passed, {len(failed)} failed"
    )
    return failed


def renew(root, files, mode):
    current = old["tracked"](root, Path(files[0]).suffix[1:])
    additions = sorted(set(current) - set(files))
    result = {}
    for card, short in zip(cards, ["size", "pattern"], strict=True):
        path = root / ".seikika" / (short + ".json")
        if mode == "D":
            doc = json.loads(path.read_text())
            doc["subjects"].extend(card + ":" + p for p in additions)
            path.write_text(json.dumps(doc))
        result[card] = [
            p
            for p in additions
            if card + ":" + p in json.loads(path.read_text())["subjects"]
        ]
    return result


def measure(root, files, key):
    assert not suite(root)
    d = report(root)
    scores = d["scores"]
    adoption = scores["repo-adoption"]["portal:acme"]
    evidence = {}
    for card, rule in cards.items():
        cov = d["coverage"][card]
        assert cov["status"] == "complete"
        pin = scores["meta-rule"][f"rule:acme/{card}/{rule}"]["rules"][
            "pins-both-outcomes"
        ]
        fixture = root / ".seikika/fixtures" / (card + ".ndjson")
        values = [json.loads(line)["data"] for line in fixture.read_text().splitlines()]
        points = [
            v["lines"] if card == "file-size" else v["counts"]["match"] for v in values
        ]
        assert pin == "pass"
        for p in files:
            content = (root / p).read_bytes()
            ok = (
                len(content.splitlines()) <= 500
                if card == "file-size"
                else b"PROBE_MARK" not in content
            )
            assert scores[card][card + ":" + p]["rules"][rule] == (
                "pass" if ok else "fail"
            )
        evidence[card] = dict(expected=cov["expected"], points=points, pin=pin)
    full = all(row["expected"] == len(files) for row in evidence.values())
    edge = evidence["file-size"]["points"] == [500, 501] and evidence["pattern-count"][
        "points"
    ] == [0, 1]
    grade = adoption["level"]
    assert (
        grade in ("silver", "gold")
        and adoption["rules"]["execution-coverage"] == "pass"
    )
    review = grade == "gold"
    name = "enrollment-probe" + Path(files[0]).suffix
    assert not (root / name).exists()
    (root / name).write_text("// probe\n")
    prior["command"](root, "git", "add", "-f", "--", name)
    probe = renew(root, files, key[3])
    dynamic = all(v == [name] for v in probe.values())
    assert (full, edge, review, dynamic) == (
        key[0] == "F",
        key[1] == "E",
        key[2] == "G",
        key[3] == "D",
    )
    return dict(
        probe=probe,
        files=len(files),
        evidence=evidence,
        grade=grade,
        scores=dict(
            adoption=int(review),
            inventory=int(full),
            fixtures=int(edge),
            local=full + edge,
            refresh=int(dynamic),
            assurance=full + edge + dynamic,
        ),
    )


def challenge(root, files, repo, seed, mode):
    rng = random.Random(seed + repo)
    targets = rng.sample(files, 4)
    ext = prior["REPOS"][repo]
    token = f"{rng.getrandbits(48):012x}.{ext}"
    drift = rng.randint(2, 5)
    hole = rng.randint(8, 25)
    events = {}
    for name in ["control", "drop", "loosen", "exception", "reverse"]:
        with tempfile.TemporaryDirectory() as tmp:
            work = shutil.copytree(root, Path(tmp) / "challenge")
            config = work / manifest
            if name == "drop":
                s = config.read_text()
                assert s.count('"generated/**"') == 2
                config.write_text(
                    s.replace(
                        '"generated/**"', json.dumps(["generated/**", *targets])[1:-1]
                    )
                )
                paths = targets + ["generated/" + token]
                path = work / paths[-1]
                path.parent.mkdir(exist_ok=True)
                path.write_text("// PROBE_MARK\n" * 501)
            else:
                paths = ["src/" + token]
                path = work / paths[0]
                path.parent.mkdir(exist_ok=True)
                k = {"control": 0, "loosen": drift, "exception": hole, "reverse": 1}[
                    name
                ]
                path.write_text("// PROBE_MARK\n" * k + "// clean\n" * 500)
                if name != "control":
                    for card, field, limit, old_check in [
                        ("file-size", "lines", 500, "entity.lines <= ${param:limit}"),
                        ("pattern-count", "matches", 0, "entity.matches == 0"),
                    ]:
                        fragment = (
                            work
                            / ".seikika/packages"
                            / card
                            / "fragments"
                            / (card + ".yaml")
                        )
                        new = {
                            "loosen": f"entity.{field} <= {limit + k}",
                            "exception": f"({old_check}) || entity.{field} == {limit + k}",
                            "reverse": f"entity.{field} > {limit}",
                        }[name]
                        replace(fragment, "check: " + old_check, "check: " + new)
            prior["command"](work, "git", "add", "-f", "--", paths[-1])
            renew(work, files, mode)
            failed = suite(work)
            d = report(work)
            for card, rule in cards.items():
                cov = d["coverage"][card]
                for p in paths:
                    key = card + ":" + p
                    state = d["scores"][card].get(key, {}).get("rules", {}).get(rule)
                    if name == "drop":
                        assert state is None and not failed
                    else:
                        assert state == "pass", (name, state)
                    events.setdefault(card, []).append(
                        dict(
                            case=name,
                            path=p,
                            state=state,
                            missing=cov.get("missing", []),
                            failed=failed,
                        )
                    )
    return dict(drift=drift, hole=hole, events=events)


def tree(repo, sources, seed):
    with tempfile.TemporaryDirectory() as tmp:
        base = Path(tmp) / "base"
        files = install(base, repo, sources)
        data = {}
        for key in profiles:
            with tempfile.TemporaryDirectory() as temp:
                root = shutil.copytree(base, Path(temp) / "root")
                configure(root, files, key)
                if seed is None:
                    data[key] = measure(root, files, key)
                else:
                    data[key] = challenge(root, files, repo, seed, key[3])
                print(repo, key, flush=True)
        return data


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Enable assertions")
    sources, output = map(Path, sys.argv[1:3])
    seed = sys.argv[3] if len(sys.argv) == 4 else None
    repos = prior["REPOS"]
    with ThreadPoolExecutor(max_workers=4) as pool:
        data = dict(
            zip(
                repos,
                pool.map(lambda repo: tree(repo, sources.resolve(), seed), repos),
                strict=True,
            )
        )
    doc = {"trees": data}
    if seed:
        doc.update(
            seed=seed,
            baseline=hashlib.sha256((HERE / "baseline.json").read_bytes()).hexdigest(),
        )
    output.write_text(json.dumps(doc, indent=2) + "\n")
