"""Post-registration challenges from an independent review. Only execute our own fixtures."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

binary = Path(sys.argv[1]).resolve()
os.environ.setdefault("SEIKIKA_NODE_TOOLS", str(Path.cwd()))
results = {}


def measure(root, *args):
    cmd = [binary, "discover", root, "--measure", "--json", *args]
    process = subprocess.run(cmd, capture_output=True)
    row = json.loads(process.stdout)
    if process.returncode != {"pass": 0, "observed": 0, "fail": 1}[row["status"]]:
        raise ValueError(row["status"])
    return row


def challenge(root, source, clean, cases):
    source.write_text(clean)
    baseline = root / "baseline.json"
    initial = measure(root)
    if initial["status"] != "observed":
        raise ValueError("No baseline")
    baseline.write_text(json.dumps(initial))
    for label, text in cases.items():
        source.write_text(text)
        extra = []
        if label == "unrelated":
            (source.parent / "helper.js").write_text("export const helper=1;\n")
            extra = ["--advance", "checked"]
        results[label] = measure(root, "--baseline", baseline, *extra)["status"]


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    cfg = root / ".seikika/gradual.json"
    cfg.parent.mkdir()
    (root / "src").mkdir()
    cfg.write_text(json.dumps({"node": ["src"]}))
    good = "export const ok=1;\n"
    bad = "const unused=1;\n" + good
    challenge(root, root / "src/check.mjs", good, {
        "unused": bad,
        "inline": '/* eslint no-unused-vars: "off" */\n' + bad,
        "mention": "// Explain the eslint-disable syntax to users\n" + good,
        "unrelated": good,
    })
    cfg.write_text(json.dumps({"rust": ["."]}))
    (root / "Cargo.toml").write_text(
        '[workspace]\n[package]\nname="pilot"\nversion="0.1.0"\nedition="2024"\n'
    )
    lib = root / "src/lib.rs"
    lib.touch()
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=root, check=True)
    good = "pub fn empty(s: &str) -> bool { s.is_empty() }\n"
    bad = good.replace("s.is_empty()", "s.len() == 0")
    challenge(root, lib, good, {
        "lenzero": bad,
        "cfg_attr": "#[cfg_attr(all(), allow(clippy::len_zero))]\n" + bad,
        "plain_allow": "#[allow(clippy::len_zero)]\n" + bad,
    })
    tasks = {"install": "yarn add eslint", "fake": "pnpm run test:tsc",
             "test:tsc": "echo ok", "setup": "rustup component add cargo clippy"}
    (root / "package.json").write_text(json.dumps({"scripts": tasks}, indent=2))
    raw = subprocess.check_output([binary, "discover", root, "--json"])
    for tool, row in json.loads(raw)["standards"].items():
        results[tool] = "candidate" if row["sites"] else "unknown"

print(json.dumps(results, indent=2, sort_keys=True))
expected = dict.fromkeys(["unused", "inline", "unrelated", "lenzero", "cfg_attr", "plain_allow"], "fail")
expected.update(mention="pass", lint="unknown", types="unknown", clippy="unknown")
sys.exit(int(results != expected))
