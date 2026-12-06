"""Capture the repository's native tools in a clean checkout. Write evidence outside it."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory


def output(*argv):
    return subprocess.check_output(argv, text=True).strip()


def clean_revision():
    subprocess.run(["git", "diff", "--quiet", "HEAD", "--"], check=True)
    if output("git", "ls-files", "--others", "--exclude-standard"):
        raise ValueError("use a clean checkout to produce revision-bound evidence")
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
        raise ValueError("checkout changed during collection")
    destination.write_text(json.dumps(dict(format="seikika-check-runs/v1", revision=revision, runs=runs))+"\n")
    # The coverage command measures evaluation. Keep native lint violations visible to CI.
    return int(any(s["state"] == "findings" for r in runs for s in r["source"]["subjects"]) or native.returncode != 0)


if __name__ == "__main__":
    sys.exit(capture(Path(sys.argv[1])))
