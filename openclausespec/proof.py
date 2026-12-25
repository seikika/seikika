"""Check the standalone Lean models against the pinned standard library."""

import os
from pathlib import Path
import subprocess
import tempfile


def check(output):
    env = dict(os.environ, LEAN_PATH=str(output))
    for module in ("Intervals", "Decisions", "Rollup"):
        subprocess.run(["lean", "-DwarningAsError=true", "-o", output / (module + ".olean"),
                        module + ".lean"], env=env, check=True)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        check(Path(folder))
