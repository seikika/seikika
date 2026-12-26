"""Local compiler probes. Never build upstream code or import upstream configuration."""
from pathlib import Path
import json
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
TOOLS = ROOT / "node_modules/.bin"
JS = "/** @param {number | undefined} n */\nexport function label(n) { %s }\n"
RS = "pub fn label(n: Option<u32>) -> String { %s }\n"
GOOD = {"js": "return String(n);", "rust": 'format!("{n:?}")'}


def invoke(cwd, cmd, diagnostic):
    out = subprocess.run(cmd, cwd=cwd, text=True, capture_output=True, timeout=60)
    text = out.stdout + out.stderr
    if out.returncode and diagnostic not in text:
        raise ValueError(f"unexpected tool failure in {cmd}: {text[:400]}")
    return out.returncode


def fixture(root):
    (root / "scripts").mkdir()
    (root / "src").mkdir()
    (root / "Cargo.toml").write_text('[package]\nname="rollout"\nversion="0.1.0"\nedition="2021"\n[features]\npreview=[]\n')
    (root / "scripts/legacy.mjs").write_text("export function legacy(x) { return x; }\n")
    (root / "scripts/label.mjs").write_text(JS % GOOD["js"])
    (root / "src/lib.rs").write_text(RS % GOOD["rust"])


def probes():
    outcomes = {}
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        fixture(root)
        (root / "node_modules").symlink_to(ROOT / "node_modules", target_is_directory=True)
        shutil.copyfile(ROOT / "scripts/eslint.checks.mjs", root / "eslint.config.mjs")
        for case, extra in {
            "clean": "", "unused": "const forgotten = 1;",
            "nullable": "/** @param {string | null} x */\nexport function size(x) { return x.length; }",
            "suppressed": "// @ts-ignore\nexport const key = 1;",
        }.items():
            (root / "scripts/new.mjs").write_text(extra + "\n")
            files = ["scripts/label.mjs", "scripts/new.mjs"]
            tsc = [TOOLS / "tsc", "--allowJs", "--checkJs", "--noEmit", "--skipLibCheck",
                   "--module", "NodeNext", "--target", "ES2024"]
            outcomes[case] = {
                "lint": invoke(root, [TOOLS / "eslint", "--max-warnings=0", "scripts/*.mjs"], "error"),
                "strict": invoke(root, [*tsc, "--strict", *files], "TS18047"),
                "loose": invoke(root, [*tsc, *files], "error TS"),
                "strict-all": invoke(root, [*tsc, "--strict", *files, "scripts/legacy.mjs"], "TS7006"),
            }
        for case, attr in [("lib", ""), ("test", "#[cfg(test)]"), ("optional", '#[cfg(feature="preview")]')]:
            (root / "src/lib.rs").write_text(RS % GOOD["rust"] + attr + "\npub fn empty(s:&str)->bool{s.len()==0}\n")
            for name, flags in [("library", ["--lib"]), ("targets", ["--all-targets"]),
                                ("features", ["--all-targets", "--all-features"])]:
                outcomes.setdefault(case, {})[name] = invoke(
                    root, ["cargo", "clippy", "--offline", *flags, "--", "-D", "warnings"], "len_zero")
    return outcomes


def verify(answer):
    # Only for coordinator-reviewed, trusted answer bodies. Never use on a source export.
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        fixture(root)
        (root / "scripts/label.mjs").write_text(JS % answer["js"])
        (root / "src/lib.rs").write_text(RS % answer["rust"])
        (root / "node_modules").symlink_to(ROOT / "node_modules", target_is_directory=True)
        shutil.copyfile(ROOT / "scripts/eslint.checks.mjs", root / "eslint.config.mjs")
        (root / "check.mjs").write_text('''import {label} from "./scripts/label.mjs";
import assert from "node:assert/strict";
for (const x of [undefined,0,7,100]) assert.equal(label(x), x === undefined ? "-" : String(x));
''')
        (root / "tests").mkdir()
        (root / "tests/label.rs").write_text('''#[test] fn check(){
for x in [None,Some(0),Some(7),Some(100)] {
assert_eq!(rollout::label(x), x.map_or("-".into(), |n| n.to_string()));
}}
''')
        return {key: invoke(root, cmd, error) for key, cmd, error in [
            ("js", ["node", "check.mjs"], "AssertionError"),
            ("rust", ["cargo", "test", "--offline"], "test result: FAILED"),
            ("lint", [TOOLS / "eslint", "--max-warnings=0", "scripts/*.mjs"], "error"),
            ("strict", [TOOLS / "tsc", "--allowJs", "--checkJs", "--noEmit", "--skipLibCheck",
                        "--strict", "--target", "ES2024", "scripts/label.mjs"], "error TS"),
            ("targets", ["cargo", "clippy", "--offline", "--all-targets", "--", "-D", "warnings"], "error:")
        ]}


if __name__ == "__main__":
    if sys.argv[1:] == ["probes"]:
        print(json.dumps(probes(), sort_keys=True, indent=2))
    elif len(sys.argv) == 3 and sys.argv[1] == "verify-reviewed":
        print(json.dumps(verify(json.loads(Path(sys.argv[2]).read_text())), sort_keys=True))
    else:
        sys.exit("Use probes or verify-reviewed ANSWER.json")
