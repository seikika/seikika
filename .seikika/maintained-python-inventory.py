"""Print the operator's Git-based roster. Run from the checkout root."""

import json
import subprocess

paths = subprocess.check_output(
    ["git", "ls-files", "-z", "--cached", "--", "*.py", ":(top,exclude)experiments/**"]
)
subjects = ["maintainer-python:" + path.decode() for path in paths.split(b"\0") if path]
print(json.dumps({"subjects": subjects}, indent=2))
