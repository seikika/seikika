"""Run the first assessor's proposed field-type trial against an existing package fixture."""
import argparse
import json
import shutil
import subprocess
import tempfile
from pathlib import Path


def exercise(cli, repo):
    results = []
    with tempfile.TemporaryDirectory() as scratch:
        package = Path(scratch) / "file-size"
        shutil.copytree(repo / "packages/file-size", package)
        fixture = package / "tests/fixtures/module-size.ndjson"
        rows = [json.loads(line) for line in fixture.read_text().splitlines()]
        selected = [row for row in rows if row.get("data", {}).get("path") == "src/ok.rs"]
        if len(selected) != 1:
            raise ValueError("expected exactly one src/ok.rs fixture")
        for value in (7, "seven"):
            selected[0]["data"]["lines"] = value
            fixture.write_text("".join(json.dumps(row) + "\n" for row in rows))
            for command in ("validate", "test"):
                run = subprocess.run([cli, command, "tests"], cwd=package, text=True, capture_output=True)
                results.append({"value": value, "command": command, "exit": run.returncode,
                                "stdout": run.stdout, "stderr": run.stderr})
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=Path.cwd())
    parser.add_argument("--cli", default="seikika")
    args = parser.parse_args()
    print(json.dumps(exercise(args.cli, args.repo), indent=2))
