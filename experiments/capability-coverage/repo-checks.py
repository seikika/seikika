"""Capture the repository's native tools in a clean checkout. Write evidence outside it."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory


def output(*argv):
    return subprocess.check_output(argv, text=True).strip()


class DirtyCheckout(ValueError):
    """Evidence is bound to a revision, so every file must match HEAD."""


def clean_revision():
    changed = output("git", "diff", "--name-only", "HEAD", "--").splitlines()
    untracked = output("git", "ls-files", "--others", "--exclude-standard").splitlines()
    if changed or untracked:
        files = [f"modified {path}" for path in changed] + [f"untracked {path}" for path in untracked]
        shown = "; ".join(files[:5]) + (f"; and {len(files) - 5} more" if len(files) > 5 else "")
        raise DirtyCheckout(
            f"use a clean checkout to produce revision-bound evidence: commit or stash {shown}"
        )
    return output("git", "rev-parse", "HEAD")


def capture(destination):
    revision = clean_revision()
    with TemporaryDirectory() as tmp:
        results = Path(tmp) / "languages.json"
        native = subprocess.run(["node", "scripts/lint-language-files.mjs"],
                                env={**os.environ, "SEIKIKA_LANGUAGE_RESULTS": str(results)}, check=False)
        if native.returncode not in (0, 1) or not results.is_file():
            raise RuntimeError("native lint run did not finish")
        runs = json.loads(results.read_text())
    roster=json.loads(output(sys.executable, ".seikika/maintained-python-inventory.py"))
    paths=[subject.removeprefix("maintainer-python:") for subject in roster["subjects"]]
    with TemporaryDirectory() as tmp:
        ruff = subprocess.run([sys.executable, "packages/capability-coverage/ruff_receipt.py",
                               "--team", "maintainers", "--capability", "python-lint", "--scope", "full",
                               "--provider", "direct", "--out", tmp, "--", *paths], check=False)
        receipts=list(Path(tmp).glob("ruff-*.json"))
        if len(receipts)!=1:
            raise RuntimeError("Ruff did not produce one complete receipt")
        [receipt]=receipts
        python = json.loads(receipt.read_text())
        if ruff.returncode not in (0, 1) or python["revision"] != revision:
            raise RuntimeError("Ruff did not complete for this revision")
        runs.extend(python["runs"])
    if clean_revision() != revision:
        raise DirtyCheckout("checkout changed during collection")
    destination.write_text(json.dumps(dict(format="seikika-check-runs/v1", revision=revision, runs=runs))+"\n")
    # The coverage command measures evaluation. Keep native lint violations visible to CI.
    return int(any(s["state"] == "findings" for r in runs for s in r["source"]["subjects"]) or native.returncode != 0)


if __name__ == "__main__":
    try:
        sys.exit(capture(Path(sys.argv[1])))
    except (ValueError, RuntimeError) as error:
        print(f"repo-checks: {error}", file=sys.stderr)
        sys.exit(2)
