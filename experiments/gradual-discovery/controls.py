"""Run regression, neutral and unavailable controls through the actual CLI."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

BINARY = str(Path(sys.argv[1]).resolve())
os.environ.setdefault("SEIKIKA_NODE_TOOLS", str(Path.cwd()))


def check(subject, *args):
    p = subprocess.run([BINARY, "discover", str(subject), "--measure", "--json", *args],
                       capture_output=True, text=True)
    result = json.loads(p.stdout)
    if p.returncode != {"pass": 0, "observed": 0, "fail": 1, "unknown": 2}[result["status"]]:
        raise RuntimeError("exit status mismatch")
    return result


def probe(tmp, family, good, bad):
    d = tmp / family
    d.mkdir()
    rust = family == "clippy"
    (d / ".seikika").mkdir()
    config = {"rust": ["."]} if rust else {"node": ["src"]}
    (d / ".seikika/gradual.json").write_text(json.dumps(config))
    (d / "src").mkdir()
    path = d / ("src/lib.rs" if rust else "src/check.mjs")
    path.write_text(good)
    if rust:
        (d / "Cargo.toml").write_text('[workspace]\n[package]\nname="pilot"\nversion="0.1.0"\nedition="2024"\n')
        subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=d, check=True)
    base = check(d)
    assert base["status"] == "observed" and base["summary"]["clean" if rust else "checked"] == 1
    target = tmp / (family + ".json")
    target.write_text(json.dumps(base))
    decisions = {}
    for case, source in [("regression", bad), ("neutral", "// context\n" + good), ("missing", None)]:
        if source:
            path.write_text(source)
        else:
            path.unlink()
        decision = check(d, "--baseline", str(target))
        decisions[case] = decision["status"]
        if case == "regression":
            assert any("new " + family in s for s in decision["issues"]), decision
    return decisions


with tempfile.TemporaryDirectory() as scratch:
    folder = Path(scratch)
    results = {
        "types": probe(folder, "types", '/** @param {string} s */\nfunction size(s) {return s.length;}\nsize("ok");\n',
                       '/** @param {string} s */\nfunction size(s) {return s.length;}\nsize(42);\n'),
        "lint": probe(folder, "lint", "export const x = 1;\n", "const unused = 1;\nexport const x = 1;\n"),
        "clippy": probe(folder, "clippy", "pub fn empty(s: &str) -> bool { s.is_empty() }\n",
                       "pub fn empty(s: &str) -> bool { s.len() == 0 }\n"),
    }
    print(json.dumps(results, indent=2, sort_keys=True))
    assert all(row == dict(regression="fail", neutral="pass", missing="unknown") for row in results.values())
