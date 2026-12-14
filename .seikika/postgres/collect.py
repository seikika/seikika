"""Project trusted local handbook decisions for this source snapshot. Never execute database commands."""

from datetime import date
import json
from pathlib import Path
import runpy
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
GUIDE = ROOT / "verification/guide"
TOPICS = ("history", "upgrade", "availability", "workload", "recovery")


def review(revision, ledger):
    # Reuse the handbook's verifier, subject binding and handling of dissent.
    # The scorecard selects all five clauses even on a revision with no SQL diff.
    handbook = runpy.run_path(str(GUIDE))
    pages = handbook["catalog"](ROOT)
    if ledger.exists():
        handbook["replay"](ROOT, pages, ledger)
    selected = {f"postgres-{topic}": pages[f"postgres-{topic}"] for topic in TOPICS}
    sys.path.insert(0, str(GUIDE))
    try:
        from inspection import plan
    finally:
        sys.path.pop(0)
    result = plan(selected, revision, [p["source"] for p in selected.values()],
                  "change", date.today(), {"agent": 0, "human": 0}, [])
    data = {"revision": revision}
    pending = (ledger.parent / (revision + ".pending")).exists()
    for row in result["inspections"]:
        if row["status"] == "fail" or (row["status"] == "pass" and not pending):
            data[row["slug"].removeprefix("postgres-")] = row["status"] == "pass"
    return {"type": "record", "kind": "review", "externalId": f"pg:{revision}", "data": data}


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def revision():
    # A developer may rehearse a staged candidate before committing it.
    # Never attach that result to the parent commit.
    if git("diff", "--name-only") or git("ls-files", "--others", "--exclude-standard"):
        return None
    tree = git("write-tree")
    return git("rev-parse", "HEAD") if tree == git("rev-parse", "HEAD^{tree}") else "tree-" + tree


def history():
    return ROOT / git("rev-parse", "--git-path", "postgres-review/history.json")


if __name__ == "__main__":
    current = revision()
    if current is None:
        print(json.dumps({"type": "record", "kind": "review", "externalId": "pg:unstaged",
                          "data": {"revision": "unstaged"}}))
    else:
        print(json.dumps(review(current, history())))
