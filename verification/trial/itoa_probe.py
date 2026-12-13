"""Run the upstream itoa integration target directly, without benchmark dependencies."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

root = Path(os.environ["SEIKIKA_SUBJECT"])
with tempfile.TemporaryDirectory() as tmp:
    lib = Path(tmp) / "libitoa.rlib"
    binary = Path(tmp) / "tests"
    rustc = ["rustc", "--edition=2021"]
    subprocess.run([*rustc, "--crate-name", "itoa", "--crate-type", "lib",
                    "src/lib.rs", "-o", lib], cwd=root, check=True)
    subprocess.run([*rustc, "--test", "tests/test.rs", "--extern", f"itoa={lib}",
                    "-o", binary], cwd=root, check=True)
    run = subprocess.run([binary], cwd=root, text=True, stdout=subprocess.PIPE)
    print(run.stdout, file=sys.stderr)
    summary = re.findall(r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; 0 measured; (\d+) filtered out;",
                         run.stdout, re.MULTILINE)
    if len(summary) != 1 or (summary[0][0], run.returncode) not in {("ok", 0), ("FAILED", 101)}:
        raise ValueError("unrecognized or incomplete run")
    facts = dict(zip(("passed", "failed", "skipped", "deselected"), map(int, summary[0][1:])))
    facts["expected_failed"] = 0
    print(json.dumps({"predicateType": "https://example.org/evidence/test-counts/v2",
                      "predicate": facts}))
