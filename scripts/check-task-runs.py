#!/usr/bin/env python3
"""Check the `run` lines of mise.toml's tasks for two mistakes `mise tasks validate` lets through.

    python3 scripts/check-task-runs.py            (part of mise run check:tasks)

1. A line that starts with a tracked script must find it executable (mode 100755 in git), or name
   its interpreter first (`bash scripts/x.sh`). Otherwise the task passes locally, where the
   checkout's file may be executable, and fails in CI with exit 126 (friction #415).
2. A `usage` argument must be quoted: `{{usage.out | quote}}`. mise substitutes it into the line
   before the shell parses it, so an unquoted path with a space splits, and `$(…)` in it runs
   (friction #416).

Prints one line per problem with the fix. Exit status: 0, 1 when a problem is found, 2 when the
tracked files cannot be listed.
"""

from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
USAGE = re.compile(r"\{\{([^{}]*\busage\.[^{}]*)\}\}")
QUOTED = re.compile(r"\|\s*quote\s*$")


def run_lines(task):
    """Each line of a task's `run`, which is a string or a list of strings and task references."""
    run = task.get("run") if isinstance(task, dict) else None
    commands = [run] if isinstance(run, str) else run or []
    for command in commands:
        if isinstance(command, str):
            yield from (line.strip() for line in command.splitlines() if line.strip())


def problems(tasks, modes):
    """Messages for `tasks` (mise.toml's [tasks] table), given git's mode for each tracked path."""
    found = []
    for name, task in tasks.items():
        for line in run_lines(task):
            program = line.split()[0].removeprefix("./")
            if modes.get(program, "100755") != "100755":
                found.append(
                    f"{name}: {program} is not executable in git (mode {modes[program]}); "
                    f"run `git update-index --chmod=+x {program}` or start the line with its interpreter"
                )
            for expression in USAGE.findall(line):
                if not QUOTED.search(expression.strip()):
                    found.append(
                        f"{name}: {{{{{expression.strip()}}}}} is substituted unquoted; "
                        f"end it with `| quote`"
                    )
    return found


def tracked_modes(root):
    listing = subprocess.run(
        ["git", "ls-files", "-s"], cwd=root, capture_output=True, text=True, check=True
    ).stdout
    modes = {}
    for line in listing.splitlines():
        meta, path = line.split("\t", 1)
        modes[path] = meta.split()[0]
    return modes


def main(root=ROOT):
    try:
        modes = tracked_modes(root)
    except (OSError, subprocess.CalledProcessError) as error:
        print(f"check-task-runs: cannot list tracked files: {error}", file=sys.stderr)
        return 2
    tasks = tomllib.loads((root / "mise.toml").read_text()).get("tasks", {})
    found = problems(tasks, modes)
    for message in found:
        print(message)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
