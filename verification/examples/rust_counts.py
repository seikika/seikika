"""Repo-owned libtest adapter for this crate or a standalone Rust file."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

subject = Path(os.environ["SEIKIKA_SUBJECT"])
if subject.is_dir():
    package = ["-p", sys.argv[1]] if len(sys.argv) == 2 else []
    run = subprocess.run(["cargo", "test", "--locked", "--no-fail-fast", *package],
                         cwd=subject, text=True, stdout=subprocess.PIPE)
else:
    with tempfile.TemporaryDirectory() as tmp:
        binary = Path(tmp) / "suite"
        subprocess.run(["rustc", "--test", subject, "-o", binary], check=True)
        run = subprocess.run([binary], text=True, stdout=subprocess.PIPE)

print(run.stdout, file=sys.stderr)
summaries = re.findall(
    r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; 0 measured; 0 filtered out;",
    run.stdout, re.MULTILINE,
)
failed = any(row[0] == "FAILED" for row in summaries)
if (not summaries or len(summaries) != run.stdout.count("test result:")
        or (failed, run.returncode) not in {(False, 0), (True, 101)}):
    raise SystemExit("unrecognized or incomplete libtest report")
counts = [sum(int(row[i]) for row in summaries) for i in (1, 2, 3)]
print(json.dumps({
    "predicateType": "https://example.org/evidence/test-counts/v1",
    "predicate": dict(zip(("passed", "failed", "skipped"), counts)),
}))
