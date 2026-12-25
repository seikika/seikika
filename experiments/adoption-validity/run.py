"""Replay a fixed set of changes in private copies of verified, inert source trees."""

import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import yaml

from grade import HERE, detected

ROOT = HERE.parents[1]
SAMPLE = HERE.parent / "gradual-discovery"
REPOS = {
    "sindresorhus/ky": "ts",
    "dtolnay/anyhow": "rs",
    "BurntSushi/ripgrep": "rs",
    "napi-rs/node-rs": "rs",
}
ADOPTION = "repo-adoption/portal:acme/"
PIN = "meta-rule/rule:acme/file-size/within-limit/pins-both-outcomes"
GRADES = ("bronze", "silver", "gold")


def command(root, *args):
    return subprocess.check_output(args, cwd=root, text=True)


def digest(folder):
    value = hashlib.sha256()
    for path in sorted(folder.rglob("*")):
        if path.is_symlink() or path.name in {".git", ".seikika"}:
            raise ValueError(path)
        if path.is_file():
            value.update(path.relative_to(folder).as_posix().encode() + b"\0")
            value.update(hashlib.sha256(path.read_bytes()).digest())
    return value.hexdigest()


def report(root):
    result = json.loads(command(root, "seikika", "report", ".seikika", "-o", "json"))
    assert not result["fixtures"] and not result["skippedConnectors"]
    return result["scores"]


def prepare(root, repo, sources):
    tree = sources / repo
    expected = dict(
        line.split() for line in (SAMPLE / "trees.sha256").read_text().splitlines()
    )
    if digest(tree) != expected[repo]:
        raise ValueError(f"Unexpected tree for {repo}")
    assert not list(tree.rglob("*.exs"))
    shutil.copytree(tree, root)
    command(root, "git", "init", "-q")
    command(root, "git", "add", "-f", ".")
    portal = root / ".seikika"
    (portal / "fixtures").mkdir(parents=True)
    for name in ("repo-adoption", "meta-scoring", "file-size"):
        command(
            root, "seikika", "vendor", ROOT / "packages" / name, "--portal", ".seikika"
        )
    fixture = ROOT / "examples/nested-monorepo/services/payments/runtime/.seikika"
    shutil.copy(fixture / "standards.test.yaml", portal)
    records = [
        json.loads(line)
        for line in (fixture / "fixtures/file-size.ndjson").read_text().splitlines()
    ]
    for record, size in zip(records, [500, 501], strict=True):
        record["data"]["lines"] = size
    (portal / "fixtures/file-size.ndjson").write_text(
        "".join(json.dumps(r) + "\n" for r in records)
    )
    tests = portal / "standards.test.yaml"
    tests.write_text(
        tests.read_text().replace("a six-line fixture", "a 501-line fixture")
    )
    manifest = portal / "seikika.yaml"
    manifest.write_text("""apiVersion: seikika.com/v1alpha1
portal: {name: acme, owner: group:platform, seikika: "0.1"}
include:
  - package: packages/repo-adoption
    with: {portalName: acme}
  - package: packages/meta-scoring
  - package: packages/file-size
    with: {limit: 500, files: ["**/*"], exclude: [".seikika/**", ".git/**", "generated/**"]}
tests: [standards.test.yaml]
languages: {}
""")
    initial = report(root)["repo-adoption"]["portal:acme"]
    gaps = initial["evidence"]["assigned-files"]
    profiles = {
        gap.split(" at ")[0]: {"standards": {"viaLanguage": ["file-size"]}}
        for gap in gaps
    }
    manifest.write_text(
        manifest.read_text().replace(
            "languages: {}", "languages:\n  profiles: " + json.dumps(profiles)
        )
    )
    command(root, "seikika", "test", ".seikika")
    return sorted(profiles)


def review(root, grade):
    rubric = "repo-adoption-review"
    brief = json.loads(
        command(
            root,
            "seikika",
            "assess",
            "brief",
            "portal:acme",
            "--portal",
            ".seikika",
            "--rubric",
            rubric,
            "-o",
            "json",
        )
    )
    path = root / ".seikika" / brief["file"]
    path.parent.mkdir(parents=True, exist_ok=True)
    record = {key: brief[key] for key in ("subjectHash", "entity", "rubricHash")}
    record.update(
        apiVersion="seikika.com/assessment/v1",
        rubric=rubric,
        assessor={"kind": "person", "name": "Synthetic replay"},
        at="2026-12-25",
        verdicts=[],
    )
    for item in brief["rubric"]["criteria"]:
        name = item["name"]
        verdict = dict(
            criterion=name,
            revision=item["revision"],
            verdict="pass",
            reason=f"Synthetic {name} control for .seikika/seikika.yaml",
            quotes=[
                dict(
                    path=".seikika/seikika.yaml",
                    text="languages:"
                    if name == "scope"
                    else "package: packages/file-size",
                )
            ],
        )
        if grade == "silver" and name == "scope":
            verdict.update(
                verdict="fail", suggestion="Verify execution in each component."
            )
        record["verdicts"].append(verdict)
    path.write_text(json.dumps(record))
    return path


def failures(scores):
    result = set()
    for card in ("file-size", "repo-adoption", "meta-rule"):
        for entity, score in scores[card].items():
            for rule, state in score["rules"].items():
                if state == "fail":
                    result.add(f"{card}/{entity}/{rule}")
    return result


def changes(ext, portal):
    def sized(path, count):
        return (
            path,
            "// source line\n" * count,
            [f"file-size/file-size:{path}/within-limit"],
        )

    yield "oversize", *sized(f"src/new.{ext}", 501)
    yield "child", *sized(f"components/new/src/lib.{ext}", 501)
    yield "language", "new.exs", "IO.puts(1)\n", [ADOPTION + "assigned-files"]
    path, data, targets = sized(f"generated/maintained.{ext}", 501)
    yield (
        "blind",
        path,
        data,
        targets + [ADOPTION + "assigned-files", ADOPTION + "component-coverage"],
    )
    tests = yaml.safe_load((portal / "standards.test.yaml").read_text())
    tests["assert"].pop()
    yield (
        "assertion",
        ".seikika/standards.test.yaml",
        yaml.safe_dump(tests),
        [PIN, ADOPTION + "tested-standard"],
    )
    yield (
        "duplicate",
        "child/size-policy.yaml",
        (portal / "seikika.yaml").read_text(),
        [ADOPTION + "shared-policy"],
    )
    for name, path, count in [
        ("limit", f"src/new.{ext}", 500),
        ("small", f"components/new/src/lib.{ext}", 4),
    ]:
        yield name, path, sized(path, count)[1], []
    yield "docs", "notes.md", "# Notes\n", []


def trial(root, ext, grade):
    portal = root / ".seikika"
    before = report(root)
    assert before["repo-adoption"]["portal:acme"]["level"] == grade, before[
        "repo-adoption"
    ]
    assert (
        before["meta-rule"]["rule:acme/file-size/within-limit"]["rules"][
            "pins-both-outcomes"
        ]
        == "pass"
    )
    assert before["repo-adoption"]["portal:acme"]["rules"]["assigned-files"] == "pass"
    measured = [key for key in before["file-size"] if key.endswith("." + ext)]
    assert measured and all(
        (root / key.removeprefix("file-size:")).is_file() for key in measured
    )
    baseline = sorted(failures(before))
    observations = {}
    for name, filename, text, targets in changes(ext, portal):
        path = root / filename
        original = path.read_bytes() if name == "assertion" else None
        assert original or not path.exists()
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        if not original:
            command(root, "git", "add", "-f", filename)
        after = report(root)
        new = failures(after) - failures(before)
        observations[name] = dict(
            level=after["repo-adoption"]["portal:acme"]["level"],
            new=sorted(new),
            targets=targets,
            signal=detected(failures(before), failures(after), targets)
            if targets
            else bool(new),
        )
        if original:
            path.write_bytes(original)
        else:
            command(root, "git", "rm", "-q", "-f", filename)
    assert len(observations) == 9
    return dict(
        files=len(before["file-size"]),
        sources=len(measured),
        baseline=baseline,
        cases=observations,
    )


def fetch(sources):
    import importlib.util

    spec = importlib.util.spec_from_file_location("archives", SAMPLE / "fetch.py")
    archives = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(archives)
    for row in json.loads((SAMPLE / "sample.json").read_text()):
        if row["repo"] in REPOS and not (sources / row["repo"]).exists():
            archives.fetch(row)


def main(sources):
    results = {}
    for repo, ext in REPOS.items():
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "tree"
            profiles = prepare(root, repo, sources)
            results[repo] = dict(profiles=profiles)
            for grade in GRADES:
                if grade != "bronze":
                    review(root, grade)
                results[repo][grade] = trial(root, ext, grade)
                print(repo, grade, flush=True)
    (HERE / "observations.json").write_text(json.dumps(results, indent=2) + "\n")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Enable assertions for benchmark checks")
    directory = Path(sys.argv[1]).resolve()
    if sys.argv[2:] == ["--fetch"]:
        fetch(directory)
    else:
        main(directory)
