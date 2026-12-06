"""Convert saved Super-Linter v9.0.0 BASH_EXEC worker output from one trusted CI job."""
import argparse
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import re
import shlex


def subject(row, workspace):
    """Recognize only single-file results with the pinned engine's exact output."""
    targets = row["V"]
    if not isinstance(targets, list) or len(targets) != 1:
        raise ValueError("expected one BASH_EXEC target")
    target, = targets
    if not isinstance(target, str) or not target.startswith(workspace + "/"):
        raise ValueError("target outside producer workspace")
    path = target[len(workspace) + 1:]
    if (not path or any(part in ("", ".", "..") for part in path.split("/"))
            or "\\" in path or not path.isprintable()):
        raise ValueError("invalid producer path")
    command = shlex.split(row["Command"])
    if command not in (["bash-exec", target], ["bash-exec", target, "true"]):
        raise ValueError(f"unexpected worker command for {path}")
    code = row["Exitval"]
    if type(code) is not int or type(row["Signal"]) is not int or row["Signal"] != 0 or row["Stderr"] != "":
        raise ValueError(f"incomplete worker result for {path}")
    stdout = row["Stdout"]
    if code == 0 and stdout == "":
        return dict(path=path, state="evaluated")
    if code == 0 and command[-1] == "true" and stdout == (
            f"{target} is being ignored because IGNORE_LIBRARY is set to true\n"):
        return dict(path=path, state="skipped")
    if code == 1 and stdout == f"Error: File:[{target}] is not executable\n":
        return dict(path=path, state="findings", rules=["executable-bit"])
    raise ValueError(f"unrecognized BASH_EXEC result for {path}")


def collect(directory, workspace, revision, team, capability, scope):
    """Verify the native lane against its input roster and aggregate exit status."""
    if not re.fullmatch(r"[a-f0-9]{40}|[a-f0-9]{64}", revision):
        raise ValueError("expected full producer Git revision")
    if not PurePosixPath(workspace).is_absolute() or str(PurePosixPath(workspace)) != workspace:
        raise ValueError("expected absolute producer workspace")
    for label in (team, capability):
        if not re.fullmatch(r"[A-Za-z0-9_.-]+", label):
            raise ValueError("invalid team or capability")
    workers = (directory / "super-linter-worker-results-BASH_EXEC.json").read_bytes()
    roster = (directory / "super-linter-file-arrays/file-array-BASH_EXEC").read_text().splitlines()
    code = int((directory / "super-linter-parallel-command-exit-code-BASH_EXEC").read_text())
    subjects = [subject(json.loads(line), workspace) for line in workers.splitlines()]
    paths = [workspace + "/" + item["path"] for item in subjects]
    if not paths or len(paths) != len(set(paths)) or sorted(paths) != sorted(roster):
        raise ValueError("worker results disagree with the BASH_EXEC file roster")
    failures = sum(item["state"] == "findings" for item in subjects)
    if code != (failures if failures <= 100 else 101):
        raise ValueError("worker results disagree with the GNU Parallel exit status")
    run = dict(id="bash-exec-" + sha256(workers).hexdigest(), provider="super-linter",
               providerVersion="9.0.0", engine="bash-exec", engineVersion="9.0.0",
               team=team, capability=capability, scope=scope, status="completed",
               source={"kind": "outcomes", "subjects": sorted(subjects, key=lambda s: s["path"])})
    return {"format": "seikika-check-runs/v1", "revision": revision, "runs": [run]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="saved super-linter-output/super-linter directory")
    parser.add_argument("--workspace", required=True, help="absolute checkout path seen by the producer")
    parser.add_argument("--revision", required=True, help="immutable revision checked out by the producing job")
    parser.add_argument("--team", required=True)
    parser.add_argument("--capability", required=True)
    parser.add_argument("--scope", choices=["full", "patch", "explicit"], required=True)
    parser.add_argument("--provider-version", choices=["9.0.0"], required=True)
    args = parser.parse_args()
    try:
        receipt = collect(args.directory, args.workspace, args.revision, args.team, args.capability, args.scope)
    except (KeyError, OSError, TypeError, ValueError) as error:
        parser.exit(1, f"no BASH_EXEC receipt: {error}\n")
    print(json.dumps(receipt))
