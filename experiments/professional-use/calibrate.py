"""Exercise the submitted-file entry point with retained positive and adverse inputs."""
from pathlib import Path
import json
import subprocess
import sys
import tempfile

reports = {}
with tempfile.TemporaryDirectory() as tmp:
    for name, content in json.loads(Path("controls.json").read_text()).items():
        target = Path(tmp) / "submission.json"
        target.write_text(content)
        run = subprocess.run([sys.executable, "grade.py", "product0", target], capture_output=True, text=True, check=True)
        reports[name] = dict(exit=run.returncode, stdout=run.stdout, result=json.loads(run.stdout))
print(json.dumps(reports, indent=2))
