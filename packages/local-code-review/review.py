"""Prepare the staged diff for OCR and read a maintainer's review attestation."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys


def git(*args, data=None, env=None):
    return subprocess.check_output(["git", *args], input=data, text=True,
                                   env=None if env is None else {**os.environ, **env}).strip()


# A candidate is named by its tree and parent alone: the same staged index gives the same commit
# whenever and by whomever it is made, so `candidate` can be rerun to check what was reviewed.
CANDIDATE = {"GIT_AUTHOR_NAME": "Open Code Review candidate", "GIT_AUTHOR_EMAIL": "candidate@localhost",
             "GIT_AUTHOR_DATE": "2000-01-01T00:00:00Z", "GIT_COMMITTER_NAME": "Open Code Review candidate",
             "GIT_COMMITTER_EMAIL": "candidate@localhost", "GIT_COMMITTER_DATE": "2000-01-01T00:00:00Z"}


def commit_tree(tree_id, message, *parents):
    args = [arg for parent in parents for arg in ("-p", parent)]
    return git("commit-tree", "--no-gpg-sign", tree_id, *args, "-m", message, env=CANDIDATE)


def empty_tree():
    return git("hash-object", "-w", "-t", "tree", "--stdin", data="")


def first_parent(revision):
    # Read the header so a shallow clone cannot mistake a boundary for a root.
    for line in git("cat-file", "commit", revision).split("\n\n", 1)[0].splitlines():
        if line.startswith("parent "):
            return line.split()[1]
    return None


def tree(revision):
    return git("rev-parse", "--verify", revision + "^{tree}") if revision else empty_tree()


def staged_base(amend):
    head = subprocess.run(["git", "rev-parse", "--verify", "--quiet", "HEAD"],
                          capture_output=True, text=True)
    if head.returncode == 1 and not amend:
        return None
    head.check_returncode()
    return first_parent(head.stdout.strip()) if amend else head.stdout.strip()


def branch_note():
    """A note when the staged files share none with the commits the branch adds to the default
    branch: often the next change, staged on the previous change's branch (#535). None otherwise."""
    for default in ("origin/HEAD", "origin/main", "main"):
        found = subprocess.run(["git", "merge-base", "HEAD", default], capture_output=True, text=True)
        if found.returncode == 0:
            break
    else:
        return None
    since = found.stdout.strip()
    own = set(git("diff", "--name-only", since, "HEAD").splitlines())
    staged = set(git("diff", "--cached", "--name-only").splitlines())
    if not own or not staged or own & staged:
        return None
    commits = git("rev-list", "--count", f"{since}..HEAD")
    return (f"note: the staged files share none with the {commits} commit(s) this branch adds to "
            f"{default}. If this is a separate change, move it to a new branch from {default} "
            f"(the staged files come along): git switch -c NAME {default}\n")


def attestation(base, result):
    return f"v1 {tree(base)} {result}"


def legacy_revision(cli, value, revision):
    """The revision a deprecated `evidenceCommand` asked for, or None when that command is the
    consumer's own producer, which then runs in place of the helper."""
    try:
        command = json.loads(value)
    except json.JSONDecodeError as error:
        cli.error(f"--legacy-command is not JSON: {error}")
    if not isinstance(command, list) or not all(isinstance(a, str) for a in command):
        cli.error("--legacy-command must be a JSON list of strings")
    if not command:
        return revision
    print("the local-code-review package's `evidenceCommand` parameter is deprecated: set `revision`, "
          "which is ignored while `evidenceCommand` is set", file=sys.stderr)
    helper = next((i for i, a in enumerate(command) if Path(a).name == "review.py"), None)
    if helper is None:
        try:
            sys.exit(subprocess.run(command, check=False).returncode)
        except OSError as error:
            cli.exit(1, f"cannot run {command[0]}: {error}\n")
    rest = command[helper + 1:]
    if rest[:1] != ["evidence"] or len(rest) > 2:
        cli.error("--legacy-command runs the review helper without `evidence [REVISION]`; set `revision`")
    return rest[1] if len(rest) == 2 else "HEAD"


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    commands = cli.add_subparsers(dest="command", required=True)
    candidate = commands.add_parser("candidate", help="print a detached commit for the current index")
    trailer = commands.add_parser("trailer", help="print the trailer after completing the review")
    for command in (candidate, trailer):
        command.add_argument("--amend", action="store_true", help="review the replacement commit's first-parent diff")
    trailer.add_argument("candidate", help="the commit ID reviewed by OCR")
    evidence = commands.add_parser("evidence", help="emit a Seikika record for a committed diff")
    evidence.add_argument("revision", nargs="?", default="HEAD")
    evidence.add_argument("--legacy-command", default="[]", help=argparse.SUPPRESS)
    args = cli.parse_args()
    if args.command == "evidence":
        wanted = legacy_revision(cli, args.legacy_command, args.revision)
        revision = git("rev-parse", "--verify", "--end-of-options", wanted + "^{commit}")
        value = attestation(first_parent(revision), tree(revision))
        trailers = git("show", "-s", "--format=%(trailers:key=Open-Code-Review,valueonly)", revision).splitlines()
        print(json.dumps({"type": "record", "kind": "commit", "externalId": "commit:" + revision,
                          "data": {"revision": revision, "reviewed": trailers == [value]}}))
        return
    base = staged_base(args.amend)
    result = git("write-tree")
    if args.command == "candidate":
        # A synthetic empty parent makes the initial diff usable by OCR's --commit mode.
        parent = base or commit_tree(empty_tree(), "Empty review base")
        print(commit_tree(result, "Staged Open Code Review candidate", parent))
        if base and (note := branch_note()):
            sys.stderr.write(note)
        return
    reviewed = git("rev-parse", "--verify", "--end-of-options", args.candidate + "^{commit}")
    if tree(reviewed) != result or tree(first_parent(reviewed)) != tree(base):
        cli.exit(1, "The staged diff changed. Prepare and review a new candidate.\n")
    print("Open-Code-Review: " + attestation(base, result))


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode)
