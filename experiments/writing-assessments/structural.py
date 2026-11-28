"""Score all sixty saved drafts with the real CLI and a pinned structural-only portal."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import tempfile
import time

from holdout import HERE, PIN, ROOT


def pinned(path):
    return subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)


def evaluate(cli):
    rows = []
    start = time.monotonic()
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        for path in [".seikika/writing/seikika.yaml", ".seikika/standards/site.yaml",
                     ".seikika/writing-skill.json", "npm/site/src/content/docs/maintainers/writing.md",
                     "npm/site/astro.config.mjs"]:
            dst = root / path
            dst.parent.mkdir(parents=True, exist_ok=True)
            dst.write_bytes(pinned(path))
        path = "npm/site/src/content/docs/operators/standards.md"
        draft = root / path
        draft.parent.mkdir(parents=True)
        env = dict(os.environ, SEIKIKA_CONNECTORS_DIR=str(cli.parent))
        for shard in ("A", "B"):
            for line in (HERE / "corpus" / f"{shard}.jsonl").read_text().splitlines():
                item = json.loads(line)
                draft.write_text("---\ntitle: " + json.dumps(item["title"]) +
                                 "\ndescription: " + json.dumps(item["readerTask"]) +
                                 "\n---\n\n" + item["draft"] + "\n")
                t = time.monotonic()
                result = subprocess.run([cli, "skills", "check", ".seikika/writing-skill.json",
                                         "site-page:" + path], cwd=root, env=env, text=True,
                                        capture_output=True, timeout=30)
                if result.returncode not in (0, 1):
                    raise RuntimeError(result.stderr)
                report = json.loads(result.stdout)
                if len(report["rules"]) != 6:
                    raise ValueError(f"Expected six pinned rules: {report}")
                rows.append({"id": item["id"], "seconds": round(time.monotonic() - t, 3),
                             "exit": result.returncode, "rules": report["rules"],
                             "level": report["level"], "verdict": "pass" if result.returncode == 0 else "fail"})
    return {"revision": PIN, "os": platform.platform(), "cpu": platform.machine(), "cpus": os.cpu_count(),
            "cliSha256": hashlib.sha256(cli.read_bytes()).hexdigest(),
            "elapsedSeconds": round(time.monotonic() - start, 3), "rows": rows}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.write_text(json.dumps(evaluate(args.cli.resolve()), indent=2) + "\n")
