#!/usr/bin/env python3
"""Report ShellCheck and shfmt results through Seikika's NDJSON runner slot."""

import argparse
import hashlib
import json
from pathlib import Path
import shlex
import subprocess
import sys


def capture(argv, acceptable=(0,)):
    result = subprocess.run(argv, capture_output=True, check=False)
    if result.returncode not in acceptable or result.stderr:
        detail = result.stderr.decode(errors="replace").strip()
        raise RuntimeError(f"{shlex.join(argv)} exited {result.returncode}: {detail}")
    return result.stdout


def json_list(parser, flag, value):
    try:
        items = json.loads(value)
    except json.JSONDecodeError as error:
        parser.error(f"{flag} is not JSON: {error}")
    if not isinstance(items, list) or not all(isinstance(i, str) for i in items):
        parser.error(f"{flag} must be a JSON list of strings")
    return items


def pathspecs(parser, args):
    """The pathspecs to check: the positional ones and --files, or, for a portal that still sets
    the package's deprecated `command` parameter, the arguments after check-shell.py in it."""
    legacy = json_list(parser, "--legacy-command", args.legacy_command)
    if legacy:
        script = next((i for i, a in enumerate(legacy) if Path(a).name == "check-shell.py"), None)
        if script is None:
            parser.error("--legacy-command does not run check-shell.py; set the `files` parameter instead")
        print("the shell package's `command` parameter is deprecated: set `files`, which is ignored "
              "while `command` is set", file=sys.stderr)
        return legacy[script + 1:]
    return [*args.pathspec, *json_list(parser, "--files", args.files)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pathspec", nargs="*", help="Git pathspecs of shell sources")
    parser.add_argument("--files", default="[]", metavar="JSON-LIST",
                        help='more pathspecs as one JSON list, as the package passes them: ["scripts/*.sh"]')
    parser.add_argument("--legacy-command", default="[]", metavar="JSON-LIST", help=argparse.SUPPRESS)
    args = parser.parse_args()
    specs = pathspecs(parser, args)
    if not specs:
        parser.error("give at least one Git pathspec")

    paths = capture([
        "git", "ls-files", "-z", "--cached", "--others", "--exclude-standard",
        "--", *specs,
    ])
    files = sorted({
        path.decode("utf-8") for path in paths.split(b"\0")
        if path and Path(path.decode("utf-8")).is_file()
    })
    if not files:
        raise RuntimeError("no shell sources match the configured Git pathspecs")

    for path in files:
        lint = ["shellcheck", "--severity=warning", "--", path]
        # A status of 1 reports findings. Other statuses indicate a failed tool invocation.
        diagnostics = json.loads(capture(
            [lint[0], "--format=json1", *lint[1:]], acceptable=(0, 1)
        ))["comments"]
        findings = [
            f"line {item['line']}: SC{item['code']} {item['message']}"
            for item in diagnostics
        ]
        format_style = ["shfmt", "-i", "2", "-ci"]
        format_command = [*format_style, "--", path]
        formatted = capture(format_command) == Path(path).read_bytes()
        print(json.dumps({
            "type": "record",
            "kind": "file",
            "externalId": f"file:{path}",
            "data": {
                "path": path,
                # The content an assessment under the package's review rubric is versioned by.
                "hash": hashlib.sha256(Path(path).read_bytes()).hexdigest()[:12],
                "findings": findings,
                "formatted": formatted,
                "lintCommand": shlex.join(lint),
                "formatCommand": shlex.join([*format_style, "-w", "--", path]),
            },
        }))


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError) as error:
        sys.exit(f"shell standard: {error}")
