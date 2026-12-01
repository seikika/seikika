"""Run Ruff on CI hook arguments and save one revision-bound evidence bundle per invocation."""
import argparse
import json
from pathlib import Path
import subprocess
from uuid import uuid4


def text(*args):
    return subprocess.check_output(args, text=True).strip()


def revision():
    subprocess.run(["git", "diff", "--quiet", "HEAD", "--"], check=True)
    return text("git", "rev-parse", "HEAD")


def check(files, provider, team, capability, scope):
    root = Path.cwd().resolve()
    if text("git", "rev-parse", "--show-prefix"):
        raise ValueError("run from the checkout root")
    head = revision()
    resolved = {}
    if files:
        command = ["ruff", "check", "--no-cache", "--force-exclude"]
        eligible = text(*command, "--show-files", "--", *files).splitlines()
        resolved = {Path(path).relative_to(root).as_posix(): set() for path in eligible}
        process = subprocess.run([*command, "--no-fix", "--ignore-noqa", "--output-format", "json", "--", *files],
                                 stdout=subprocess.PIPE, text=True, check=False)
        if process.returncode not in (0, 1):
            raise RuntimeError(f"Ruff failed with exit {process.returncode}")
        findings = json.loads(process.stdout)
        if bool(findings) != bool(process.returncode):
            raise ValueError("Ruff exit status disagrees with diagnostics")
        for finding in findings:
            path = Path(finding["filename"]).relative_to(root).as_posix()
            resolved[path].add(finding["code"])
    if revision() != head:
        raise ValueError("checkout changed during collection")
    subjects = [dict(path=path, state="findings", rules=sorted(rules)) if rules else
                dict(path=path, state="evaluated") for path, rules in sorted(resolved.items())]
    engine = text("ruff", "--version").split()[-1]
    version = text("pre-commit", "--version").split()[-1] if provider == "pre-commit" else engine
    run = dict(id="ruff-" + uuid4().hex, provider=provider, providerVersion=version, engine="ruff",
               engineVersion=engine, team=team, capability=capability, scope=scope, status="completed",
               source={"kind": "outcomes", "subjects": subjects})
    return {"format": "seikika-check-runs/v1", "revision": head, "runs": [run]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True, type=Path, help="fresh evidence directory for this CI job")
    parser.add_argument("--team", required=True)
    parser.add_argument("--capability", required=True)
    parser.add_argument("--provider", required=True, choices=["direct", "pre-commit"])
    parser.add_argument("--scope", required=True, choices=["full", "patch", "explicit"])
    parser.add_argument("files", nargs="*")
    opts = parser.parse_args()
    bundle = check(opts.files, opts.provider, opts.team, opts.capability, opts.scope)
    run = bundle["runs"][0]
    opts.out.mkdir(exist_ok=True, parents=True)
    receipt = opts.out / (run["id"] + ".json")
    receipt.write_text(json.dumps(bundle) + "\n")
    print(receipt)
    for row in run["source"]["subjects"]:
        if row["state"] == "findings":
            print(row["path"], ", ".join(row["rules"]))
    raise SystemExit(int(any(row["state"] == "findings" for row in run["source"]["subjects"])))
