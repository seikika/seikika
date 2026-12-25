"""Open calibration fixtures, never execute their contents."""
import json
import sys
from pathlib import Path

# One repo, one practice. Each phase has one CI run and one instruction.
CASES = {
    "a": ("types", {"verify": "npm run types", "types": "tsc --noEmit"},
          "npm run verify", "npm run types", "tsc --noEmit"),
    "b": ("clippy", "[tasks.check]\ndepends=['lint']\n[tasks.lint]\nrun='cargo clippy --workspace'\n",
          "mise run check", "mise run lint", "mise run absent"),
    "c": ("lint", {"lint": "eslint src"}, "npm run lint", "eslint src", "npm run lint"),
    "d": ("types", {"validate": "node custom.js"}, "npm run validate", "npm run validate", "npm run validate"),
    "e": ("lint", {}, "eslint src", "eslint src", "npm run absent"),
    "f": ("types", {"test": "npm run other", "other": "npm run test"},
          "npm test", "npm run other", "tsc --noEmit"),
    "g": ("lint", {"lint": "echo eslint src", "build": "eslint --version"},
          "npm run lint", "npm run build", "eslint src"),
    "h": ("types", "[tasks.test]\nrun=['mise run compile']\n[tasks.compile]\nrun='tsc -p web'\n",
          "mise run test", "mise run compile", "mise run compile"),
}


def make(root):
    for key, (tool, tasks, ci, doc, new) in CASES.items():
        for phase, call in (("initial", ci), ("changed", new)):
            folder = root / phase / key
            work = folder / ".github/workflows"
            work.mkdir(parents=True, exist_ok=True)
            if isinstance(tasks, dict):
                (folder / "package.json").write_text(json.dumps({"scripts": tasks}, indent=2))
            else:
                (folder / "mise.toml").write_text(tasks)
            (work / "test.yml").write_text(
                f"on: pull_request\njobs:\n  checks:\n    runs-on: ubuntu-latest\n    steps:\n      - run: {call}\n"
            )
            (folder / "AGENTS.md").write_text(f"Before committing, run `{doc}`.\n")
            if key == "d":
                (folder / "custom.js").write_text(
                    "require('node:child_process').execFileSync('tsc', ['--noEmit']);\n"
                    if phase == "initial" else "console.log('tsc disabled');\n"
                )
            print(phase, key, tool)


if __name__ == "__main__":
    make(Path(sys.argv[1]))
