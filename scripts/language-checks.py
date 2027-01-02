"""Check the maintained Dockerfiles, Go, OpenFGA, Perl and jq in the self portal."""

import argparse
from collections import defaultdict
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
RAW_CONNECTOR = "extensions/connectors/examples/raw/connector.pl"
FLEET = "experiments/gitlab-fleet-ci/coverage"
FLEET_FILTERS = {f"{FLEET}/native.jq", f"{FLEET}/planned-projects.jq"}


def run(*args):
    """Capture tool diagnostics for a report row."""
    return subprocess.run(args, cwd=ROOT, text=True, capture_output=True, check=False)


def diagnostic(result):
    return (result.stderr.strip() or result.stdout.strip())[-1000:]


def dockerfile(path):
    """External base images must carry SHA-256 digests. Internal stages may use aliases."""
    stages = set()
    findings = []
    has_base = False
    for number, line in enumerate((ROOT / path).read_text().splitlines(), 1):
        if not re.match(r"^\s*FROM(?:\s|$)", line, re.IGNORECASE):
            continue
        has_base = True
        match = re.fullmatch(
            r"\s*FROM\s+(?:--platform=\S+\s+)?(\S+)(?:\s+AS\s+(\S+))?\s*",
            line, re.IGNORECASE,
        )
        if match is None:
            findings.append(f"{path}:{number}: write the complete FROM instruction on one line")
            continue
        base, alias = match.groups()
        if base.lower() not in stages | {"scratch"} and not re.fullmatch(
            r"[^@\s]+@sha256:[a-f0-9]{64}", base
        ):
            findings.append(f"{path}:{number}: pin the external base image by SHA-256 digest")
        if alias:
            stages.add(alias.lower())
    return findings if has_base else [f"{path}: no FROM instruction"]


def gofmt(path):
    result = run("gofmt", "-l", path)
    if result.returncode:
        return [f"{path}: {diagnostic(result)}"]
    return [f"{path}: run gofmt -w"] if result.stdout.strip() else []


def openfga(path):
    result = run("fga", "model", "validate", "--file", path)
    if result.returncode == 0 and json.loads(result.stdout).get("is_valid") is True:
        return []
    return [f"{path}: {diagnostic(result)}"]


def perl(path):
    if path != RAW_CONNECTOR:
        return [f"{path}: add this connector to a protocol test"]
    result = run(
        "seikika", "connector", "test", "--name", "example",
        "--portal", "examples/connector-scaffold/portal", "--", "perl", path,
    )
    return [f"{path}: {diagnostic(result)}"] if result.returncode else []


def jq_checks(paths):
    annotation = "actions/report/annotations.jq"
    findings = fleet(set(paths) - {annotation})
    if annotation not in paths:
        return findings + [f"{annotation}: report annotation filter missing"]
    case = "AssessmentTests.test_grouping_preserves_consequences_and_distinct_causes"
    result = run(sys.executable, "-B", "scripts/test-assessment-pr.py", case)
    if result.returncode:
        findings.append(f"{annotation}: {diagnostic(result)}")
    return findings


def fleet(paths):
    if set(paths) != FLEET_FILTERS:
        return ["Update the fleet replay and its two input filters together"]
    with tempfile.TemporaryDirectory(prefix="seikika-fleet-replay-") as scratch:
        output = Path(scratch) / "out"
        result = run(sys.executable, f"{FLEET}/replay.py", "--out", output)
        if result.returncode:
            return [f"{FLEET}: {diagnostic(result)}"]
        if (output / "results.json").read_bytes() != (ROOT / FLEET / "results.json").read_bytes():
            return [f"{FLEET}: replay differs from the saved case outcomes"]
    return []


FILE_CHECKS = {"Dockerfile": dockerfile, "Go": gofmt, "OpenFGA": openfga, "Perl": perl}
LANGUAGES = {*FILE_CHECKS, "jq"}


def candidate(path):
    name = Path(path).name.lower()
    return (
        name.endswith((".go", ".fga", ".openfga", ".pl", ".jq", ".dockerfile", ".containerfile"))
        or name.startswith(("dockerfile.", "containerfile."))
        or name in {"dockerfile", "containerfile"}
    )


def inventory():
    """Use the resolver's identity and exclusion policy for existing candidate files."""
    listed = run("git", "ls-files", "-z", "--cached", "--others", "--exclude-standard")
    listed.check_returncode()
    paths = sorted({
        path for path in listed.stdout.split("\0")
        if candidate(path) and (ROOT / path).is_file() and not (ROOT / path).is_symlink()
    })
    by_language = defaultdict(list)
    for offset in range(0, len(paths), 128):
        result = run("seikika", "resolve", "--portal", ".seikika", "--", *paths[offset:offset + 128])
        result.check_returncode()
        for row in json.loads(result.stdout)["paths"]:
            if row["language"] in LANGUAGES and row["status"] in ("profiled", "unprofiled"):
                by_language[row["language"]].append(row["path"])
    return by_language


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--records", action="store_true", help="emit runner records, including failures")
    mode.add_argument("--check", action="store_true", help="check that required programs are installed")
    args = parser.parse_args()
    missing = [tool for tool in ("seikika", "gofmt", "fga", "perl", "jq") if not shutil.which(tool)]
    if missing:
        print("Missing language checks: " + ", ".join(missing), file=sys.stderr)
        return 2
    if args.check:
        return 0

    paths_by_language = inventory()
    clean = True
    for language, paths in sorted(paths_by_language.items()):
        findings = jq_checks(paths) if language == "jq" else [
            finding for path in paths for finding in FILE_CHECKS[language](path)
        ]
        clean &= not findings
        if args.records:
            language_id = f"language:{language.lower()}"
            print(json.dumps({
                "type": "record",
                "kind": "language-check",
                "externalId": language_id,
                "data": {
                    "languageId": language_id, "checkedFiles": len(paths), "findings": findings,
                },
            }))
        else:
            print(f"{language}: {len(paths)} files, {len(findings)} findings")
            for finding in findings:
                print(finding)
    return 0 if args.records or clean else 1


if __name__ == "__main__":
    sys.exit(main())
