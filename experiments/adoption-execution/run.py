"""Run from the checkout root with the matching CLI and connectors on PATH."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile

import yaml

from grade import HERE, FAULTS, CLEAN, PIN

# Reuse the original fixture installer and synthetic review writer unchanged.
PREVIOUS = HERE.parent / "adoption-validity"
sys.path.insert(0, str(PREVIOUS))
local_grader = sys.modules.pop("grade")
prior = runpy.run_path(str(PREVIOUS / "run.py"))
sys.path.pop(0)
sys.modules["grade"] = local_grader
ARMS = ("bronze", "silver", "silver-full", "gold-one", "gold-full", "gold-sync")


def tracked(root, ext):
    data = subprocess.check_output(
        ["git", "ls-files", "-z", "--", f"*.{ext}", ":(exclude).seikika/**"], cwd=root
    )
    return sorted(p.decode() for p in data.split(b"\0") if p)


def enroll(root, paths):
    roster = root / ".seikika/enrolled.json"
    roster.write_text(
        json.dumps({"subjects": ["file-size:" + p for p in paths]}, indent=2) + "\n"
    )


def observe(root, paths, target=None):
    result = subprocess.run(
        ["seikika", "report", ".seikika", "-o", "json"],
        cwd=root,
        text=True,
        capture_output=True,
        timeout=120,
        check=False,
    )
    if result.returncode not in (0, 1):
        raise RuntimeError(result.stderr)
    doc = json.loads(result.stdout)
    assert not doc["fixtures"] and not doc["skippedConnectors"]
    scores = doc["scores"]
    adoption = scores["repo-adoption"]["portal:acme"]
    coverage = doc.get("coverage", {}).get("file-size", {})
    if paths:
        assert coverage["status"] in ("complete", "incomplete") and coverage[
            "expected"
        ] == len(paths)
    else:
        assert not coverage
    assert result.returncode == int(coverage.get("status") == "incomplete"), (
        result.stderr
    )
    files = scores["file-size"]
    return dict(
        level=adoption["level"],
        execution=adoption["rules"]["execution-coverage"],
        assignment=adoption.get("evidence", {}).get("assigned-files", []),
        failures=sorted(prior["failures"](scores)),
        exit=result.returncode,
        missing=coverage.get("missing", []),
        skipped=coverage.get("skipped", []),
        unknown=coverage.get("unknown", []),
        reported=len(files),
        target=files.get(f"file-size:{target}", {})
        .get("rules", {})
        .get("within-limit"),
    )


def edit(root, case, ext, first, last):
    manifest = root / ".seikika/seikika.yaml"
    if case.startswith("omit-"):
        path = first if case == "omit-first" else last
        text = manifest.read_text()
        assert text.count('"generated/**"') == 1
        manifest.write_text(text.replace('"generated/**"', f'"generated/**", "{path}"'))
        return path
    if case in ("growth", "limit"):
        path = root / last
        lines = path.read_bytes().splitlines(keepends=True)
        if not lines[-1].endswith(b"\n"):
            lines[-1] += b"\n"
        count = 501 if case == "growth" else 500
        path.write_bytes(
            b"".join(lines) + b"// additional source\n" * (count - len(lines))
        )
        assert len(path.read_bytes().splitlines()) == count
        return last
    if case in ("retire", "rename"):
        if case == "retire":
            (root / last).unlink()
        else:
            dest = Path(last).with_name("renamed-" + Path(last).name)
            assert not (root / dest).exists()
            (root / last).rename(root / dest)
        return last
    if case == "assertion":
        tests = root / ".seikika/standards.test.yaml"
        doc = yaml.safe_load(tests.read_text())
        assert "oversize" in doc["assert"].pop()["expect"]
        tests.write_text(yaml.safe_dump(doc))
        return ".seikika/standards.test.yaml"
    line = "// additional source\n"
    name, content = {
        "language": ("new.exs", "IO.puts(1)\n"),
        "docs": ("notes.md", "# Notes\n"),
        "hidden": (f"generated/maintained.{ext}", line * 501),
        "component": (f"components/new/src/lib.{ext}", line * 501),
        "small": (f"components/new/src/lib.{ext}", line * 4),
    }[case]
    path = root / name
    assert not path.exists()
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content)
    return name


def panel(base, arm, ext, original, first, last):
    with tempfile.TemporaryDirectory() as tmp:
        root = shutil.copytree(base, Path(tmp) / "baseline")
        manifest = root / ".seikika/seikika.yaml"
        roster = [] if "-" not in arm else ([first] if arm == "gold-one" else original)
        if roster:
            manifest.write_text(
                manifest.read_text().replace(
                    "name: acme,",
                    "name: acme, expectedInventories: {file-size: enrolled.json},",
                )
            )
            enroll(root, roster)
        grade = arm.split("-")[0]
        if grade != "bronze":
            prior["review"](root, grade)
        before = observe(root, roster)
        assert before["level"] == grade, (arm, before)
        assert not before["assignment"] and not before["unknown"]
        assert (
            PIN not in before["failures"]
            and not before["missing"]
            and not before["skipped"]
        )
        cases = {}
        for case in FAULTS + CLEAN:
            with tempfile.TemporaryDirectory() as scratch:
                work = shutil.copytree(root, Path(scratch) / "case")
                path = edit(work, case, ext, first, last)
                if case not in ("assertion", "omit-first", "omit-last"):
                    prior["command"](
                        work,
                        "git",
                        "add",
                        "-f",
                        "-A",
                        "--",
                        ".",
                        ":(exclude).seikika/**",
                    )
                current = tracked(work, ext)
                added = set(current) - set(original)
                removed = set(original) - set(current)
                if case in ("component", "hidden", "small"):
                    assert added == {path} and not removed
                elif case in ("retire", "rename"):
                    assert removed == {last} and len(added) == int(case == "rename")
                else:
                    assert current == original
                if case in ("language", "docs"):
                    prior["command"](work, "git", "ls-files", "--error-unmatch", path)
                membership = current if arm == "gold-sync" else roster
                if arm == "gold-sync":
                    enroll(work, membership)
                after = observe(work, membership, path)
                if case == "limit":
                    assert after["target"] == "pass" or after["target"] == "fail"
                cases[case] = dict(
                    path=path,
                    after=after,
                    added=sorted(added),
                    removed=sorted(removed),
                    enrolled=sorted(set(membership) - set(roster)),
                    retired=sorted(set(roster) - set(membership)),
                )
        return dict(roster=roster, before=before, cases=cases)


def tree(repo, sources):
    ext = prior["REPOS"][repo]
    with tempfile.TemporaryDirectory() as tmp:
        base = Path(tmp) / "tree"
        profiles = prior["prepare"](base, repo, sources)
        files = tracked(base, ext)
        small = [
            p
            for p in files
            if set(Path(p).parts) & {"src", "source"}
            and 0 < len((base / p).read_bytes().splitlines()) <= 450
        ]
        first, last = small[0], small[-1]
        assert first != last
        scores = prior["report"](base)
        for p in (first, last):
            assert (
                scores["file-size"]["file-size:" + p]["rules"]["within-limit"] == "pass"
            )
        arms = {}
        for arm in ARMS:
            arms[arm] = panel(base, arm, ext, files, first, last)
            print(repo, arm, flush=True)
        return dict(profiles=profiles, files=files, first=first, last=last, arms=arms)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    repos = prior["REPOS"]
    with ThreadPoolExecutor(max_workers=4) as pool:
        results = dict(
            zip(
                repos,
                pool.map(lambda r: tree(r, args.sources.resolve()), repos),
                strict=True,
            )
        )
    args.output.write_text(json.dumps(results, indent=2) + "\n")
