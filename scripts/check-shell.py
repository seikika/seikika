"""Run ShellCheck and shfmt over the maintained shell scripts and the Bats suite.

    python3 scripts/check-shell.py

The pathspecs match the maintainer-shell include in .seikika/seikika.yaml, so this fast check
covers the files the ratchet scores. ShellCheck on the .bats files catches a bare `!` that can
never fail a test (SC2314). Needs git, shellcheck 0.11.0 and shfmt 3.12.0 (mise.toml pins them).

Exit status: 0 when every file passes; 1 when ShellCheck or shfmt reports a finding or is
missing, or no file matches the pathspecs.
"""

import subprocess
import sys

PATHSPECS = [
    "scripts/*.sh",
    "actions/*.sh",
    "tests/shell/*.bats",
    "plugins/seikika-repository/skills/seikika-repository-workflow/assets/pre-commit",
    "plugins/seikika-repository/skills/seikika-repository-workflow/assets/pre-push",
]


def main() -> int:
    root = subprocess.run(
        ["git", "rev-parse", "--show-toplevel"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    listed = subprocess.run(
        ["git", "ls-files", "--", *PATHSPECS],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.splitlines()
    if not listed:
        print("no shell files match the maintainer-shell pathspecs", file=sys.stderr)
        return 1
    checks = [
        ["shellcheck", "--severity=warning", "--", *listed],
        ["shfmt", "-i", "2", "-ci", "-d", "--", *listed],
    ]
    # Run both tools so one pass reports every finding.
    statuses = [run(cmd, root) for cmd in checks]
    return 1 if any(statuses) else 0


def run(cmd: list[str], root: str) -> int:
    try:
        return subprocess.run(cmd, cwd=root).returncode
    except FileNotFoundError:
        print(f"{cmd[0]} is not on PATH: run `mise install`", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
