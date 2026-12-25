"""Check the frozen inputs, run the CLI twice and emit first-site calls for blind review."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from grade import ARMS, HERE, TOOLS, load, validate_paths


def digest(root):
    h = hashlib.sha256()
    for path in sorted(p for p in root.rglob("*") if p.is_file()):
        h.update(path.relative_to(root).as_posix().encode() + b"\0")
        h.update(hashlib.sha256(path.read_bytes()).digest())
    return h.hexdigest()


def call(binary, project, mode, hints):
    args = [binary, "discover", str(project), "--mode", mode, "--json"]
    if mode == "annotated":
        args.extend(["--annotations", str(hints)])
    return subprocess.check_output(args)


def trial(binary, folder):
    pins = dict(line.split() for line in (HERE / "trees.sha256").read_text().splitlines())
    annotations = load("annotations.json")
    predictions = {k: [] for k in ARMS}
    logs = []
    with tempfile.TemporaryDirectory() as tmp:
        hints = Path(tmp) / "annotations.json"
        for row in load("sample.json"):
            name = row["repo"]
            root = folder / name
            if digest(root) != pins[name]:
                raise ValueError("source changed: " + name)
            validate_paths(annotations[name], root)
            hints.write_text(json.dumps(dict(tasks=annotations[name])))
            for mode in ARMS:
                raw = call(binary, root, mode, hints)
                if raw != call(binary, root, mode, hints):
                    raise ValueError("non-deterministic result")
                result = json.loads(raw)
                logs.append(dict(repo=name, mode=mode, gaps=result["gaps"],
                                 sha256=hashlib.sha256(raw).hexdigest()))
                for tool in TOOLS:
                    sites = result["standards"][tool]["sites"]
                    predictions[mode].append(dict(repo=name, sha=row["sha"], tool=tool,
                                                  decision="yes" if sites else "unknown",
                                                  evidence=sites[0] if sites else "no candidate"))
    return dict(predictions=predictions, runs=logs)


if __name__ == "__main__":
    out = Path(sys.argv[3])
    out.mkdir(parents=True, exist_ok=True)
    for key, data in trial(sys.argv[1], Path(sys.argv[2])).items():
        (out / (key + ".json")).write_text(json.dumps(data, indent=2) + "\n")
