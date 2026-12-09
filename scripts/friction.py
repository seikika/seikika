#!/usr/bin/env python3
"""Report developer-experience friction as GitHub issues: one issue per Friction-Key, no duplicates.

    python3 scripts/friction.py find KEY [--similar]           # mise run friction:find KEY
    python3 scripts/friction.py report --key KEY --layer LAYER --title TITLE --body-file FILE [--dry-run]
    python3 scripts/friction.py labels [--dry-run]             # mise run friction:labels
    python3 scripts/friction.py audit [--fix]                  # mise run friction:audit
    python3 scripts/friction.py report --kind health ...       # a repository-health finding

The standard is docs/design/friction-reports.md (D01M96BRJD6A4VTSAFRW5QRPRPT). `report` looks
the key up among every issue labelled `friction`, open or closed. It then comments on the issue
that already has the key (reopening one closed as completed first), or opens a new issue labelled
`friction`, `area:AREA` and `layer:LAYER`. If two sessions open the same key at once, the later
issue is closed as a duplicate of the earlier one. Every call goes through `gh api`, with the
caller's login, against --repo (default seikika/seikika).

`--kind health` does the same for a repository-health finding (D01M974GY521ZQJ5WYY5BY2P3E1): a
defect or gap a review found that no check catches yet. Its issues are labelled `health` and
keyed by a `Finding-Key:` line; the areas, layers, sightings and races are the friction ones.

Exit status: 0 on success; 1 when `find` finds no issue or `audit` finds a problem; 2 on a usage
error or a failed GitHub call.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import urllib.parse
from pathlib import Path
from typing import NamedTuple

REPO = "seikika/seikika"
DUPLICATE = "duplicate"


class Kind(NamedTuple):
    """One family of keyed issues: the label that marks it and the body line that holds the key."""

    label: str
    color: str
    description: str
    field: str


# Each kind is its own namespace: a key is looked up only among the issues with its kind's label.
KINDS = {
    "friction": Kind("friction", "d93f0b", "Developer-experience friction: something in the loop cost time "
                     "(docs/design/friction-reports.md)", "Friction-Key"),
    "health": Kind("health", "b60205", "A review's finding that no check catches yet "
                   "(docs/design/friction-reports.md)", "Finding-Key"),
}
FRICTION = KINDS["friction"]

# The four SDLC layers (docs/sdlc.md, D63, D87): whose loop the friction is in.
LAYERS = {
    "maintainer": "Building and verifying Seikika itself",
    "package-author": "Proving and versioning standards and connectors other teams reuse",
    "operator": "Choosing standards and gates for a portal",
    "user": "Building apps on portal evidence and actions",
}
# Where the friction is. The key's first part is one of these, and so is its area label.
AREAS = {
    "cli": "The seikika binary: its commands, flags and messages",
    "ci": "GitHub workflows and composite actions",
    "tasks": "mise tasks and the task-runner package",
    "tools": "Installing and pinning third-party tools",
    "helpers": "Maintainer scripts: sync, local review, decision ids, research log",
    "checks": "Repository checks, rehearsals and the ratchet",
    "build": "cargo, pnpm and generated files",
    "environment": "Cloud sessions, sandboxes and network access",
    "docs": "AGENTS.md, design docs and skills",
    "code": "Seikika's own source: a bug or a risky pattern in a crate, package or script",
    "security": "Supply chain, advisories, secrets and authentication",
    "tests": "Test suites, fuzzing and coverage",
}
LAYER_COLOR = "1d76db"
AREA_COLOR = "c5def5"

KEY = re.compile(r"^(?P<area>[a-z]+)/(?P<slug>[a-z0-9]+(?:-[a-z0-9]+)*)$")
# The key and layer as `report` writes them, or as an issue form renders its fields.
FIELD = r"^(?:{name}:[ \t]*(\S+)[ \t]*$|#+[ \t]*{name}[ \t]*\n+[ \t]*(\S+)[ \t]*$)"


class GitHubError(Exception):
    pass


class GitHub:
    """`gh api` with a JSON body on stdin, so multi-line bodies and label lists pass unchanged."""

    def __init__(self, repo: str):
        self.repo = repo

    def api(self, method: str, path: str, body: dict | None = None):
        command = ["gh", "api", "--method", method, path.replace("{repo}", self.repo)]
        if body is not None:
            command += ["--input", "-"]
        done = subprocess.run(command, input=None if body is None else json.dumps(body),
                              capture_output=True, text=True, check=False)
        if done.returncode != 0:
            raise GitHubError(f"gh api {method} {command[4]}: {done.stderr.strip() or done.stdout.strip()}")
        return json.loads(done.stdout) if done.stdout.strip() else None


def field(body: str | None, name: str) -> str | None:
    """The value of `Name: value`, or of a `### Name` heading's first line, in an issue body."""
    text = (body or "").replace("\r\n", "\n")  # bodies edited in the web interface keep CRLF
    hit = re.search(FIELD.format(name=re.escape(name)), text, re.MULTILINE | re.IGNORECASE)
    return (hit.group(1) or hit.group(2)) if hit else None


def check_key(key: str) -> str:
    """The key's area, or a ValueError that says what a key looks like."""
    hit = KEY.match(key)
    if not hit or hit["area"] not in AREAS or not 3 <= len(hit["slug"]) <= 60:
        raise ValueError(f"{key!r} is not AREA/slug: AREA is one of {', '.join(AREAS)}; "
                         "the slug is 3-60 lower-case letters, digits and hyphens naming the component and the symptom")
    return hit["area"]


def labels_for(key: str, layer: str, kind: Kind = FRICTION) -> list[str]:
    return [kind.label, f"area:{check_key(key)}", f"layer:{layer}"]


def friction_issues(gh, kind: Kind = FRICTION) -> list[dict]:
    """Every issue with the kind's label, open and closed, oldest first. The list endpoint, not
    search, so an issue opened a moment ago is already there. Oldest first, so an issue opened
    during the read lands on the last page instead of pushing one onto the next."""
    issues, page = {}, 1
    while True:
        batch = gh.api("GET", f"repos/{{repo}}/issues?labels={kind.label}&state=all&sort=created"
                              f"&direction=asc&per_page=100&page={page}")
        issues |= {issue["number"]: issue for issue in batch if "pull_request" not in issue}
        if len(batch) < 100:
            return [issues[number] for number in sorted(issues)]
        page += 1


def closed_duplicate(issue: dict) -> bool:
    return issue["state"] == "closed" and DUPLICATE in {label["name"] for label in issue.get("labels", [])}


def find(gh, key: str, kind: Kind = FRICTION) -> list[dict]:
    """The issues with this key, oldest first."""
    return [issue for issue in friction_issues(gh, kind) if field(issue.get("body"), kind.field) == key]


SIGHTING = ("Seen again.", "Recurred after the fix.")


def sightings(gh, issue: dict) -> int:
    """How often the friction was reported: the issue, plus each sighting comment on it. Not 👍
    reactions: GitHub keeps one per login, and agent sessions often share one."""
    if not issue.get("comments"):
        return 1
    return 1 + sum((c.get("body") or "").startswith(SIGHTING) for c in comments(gh, issue["number"]))


def similar(gh, key: str) -> list[dict]:
    """Issues whose title or body share the slug's words: a reporter's check for the same
    friction under another key. A hint only: `find` reads the issue list, which is the authority."""
    words = " ".join(KEY.match(key)["slug"].split("-"))
    query = urllib.parse.quote(f"repo:{gh.repo} is:issue {words}")
    return gh.api("GET", f"search/issues?q={query}&per_page=10").get("items", [])


def body_for(key: str, layer: str, text: str, kind: Kind = FRICTION) -> str:
    return f"{kind.field}: {key}\nLayer: {layer}\n\n{text.strip()}\n"


def comments(gh, number: int) -> list[dict]:
    found, page = [], 1
    while True:
        batch = gh.api("GET", f"repos/{{repo}}/issues/{number}/comments?per_page=100&page={page}")
        found += batch
        if len(batch) < 100:
            return found
        page += 1


def duplicate_of(gh, issue: dict) -> int | None:
    """N from the newest `Duplicate of #N` comment on the issue, if it names another issue."""
    for comment in reversed(comments(gh, issue["number"])):
        hit = re.search(r"Duplicate of #(\d+)", comment.get("body") or "")
        if hit and int(hit[1]) != issue["number"]:
            return int(hit[1])
    return None


def target_of(gh, matches: list[dict]) -> dict | None:
    """The issue a sighting goes to: the open one, else the latest closed as completed (the fix
    did not hold), else the latest closed for another reason (a decision; it stays closed).
    Closed duplicates are passed over while the key has another issue. When it has none, as after
    a maintainer merges two keys, the sighting follows the duplicate's `Duplicate of #N` comment,
    so the key never gets a fresh issue."""
    live = [issue for issue in matches if not closed_duplicate(issue)]
    if not live and matches:
        issue, seen = matches[-1], set()
        # Follow a chain of merges (a race loser, then a maintainer's merge) a few steps; a link
        # that is missing or loops leaves the sighting on the last issue reached.
        while closed_duplicate(issue) and issue["number"] not in seen and len(seen) < 5:
            seen.add(issue["number"])
            number = duplicate_of(gh, issue)
            try:
                issue = gh.api("GET", f"repos/{{repo}}/issues/{number}") if number else issue
            except GitHubError:
                break
        return issue
    return (next((i for i in live if i["state"] == "open"), None)
            or next((i for i in reversed(live) if i.get("state_reason") == "completed"), None)
            or (live[-1] if live else None))


def report(gh, key: str, layer: str, title: str, text: str, dry_run: bool = False,
           kind: Kind = FRICTION) -> tuple[str, int | None]:
    """File one sighting. Returns what was done and the issue it was done to."""
    if layer not in LAYERS:
        raise ValueError(f"layer {layer!r} is not one of {', '.join(LAYERS)}")
    labels = labels_for(key, layer, kind)
    target = target_of(gh, find(gh, key, kind))
    if target is None:
        if dry_run:
            return "would open", None
        number = gh.api("POST", "repos/{repo}/issues",
                        {"title": title, "body": body_for(key, layer, text, kind), "labels": labels})["number"]
        others = [issue for issue in find(gh, key, kind) if issue["number"] != number]
        # The earliest issue for a key wins; one opened after this one is the other session's to close.
        if not others or others[0]["number"] > number:
            return "opened", number
        # Another session opened the same key first: keep its issue, add this sighting there.
        target = target_of(gh, others)
        gh.api("POST", f"repos/{{repo}}/issues/{number}/comments", {"body": f"Duplicate of #{target['number']}."})
        gh.api("POST", f"repos/{{repo}}/issues/{number}/labels", {"labels": [DUPLICATE]})
        gh.api("PATCH", f"repos/{{repo}}/issues/{number}", {"state": "closed", "state_reason": "not_planned"})
    reopen = target["state"] == "closed" and target.get("state_reason") == "completed"
    if dry_run:
        return ("would reopen" if reopen else "would comment on"), target["number"]
    # The comment goes last: it is the one call that is not idempotent, so a retry after a
    # failure part-way never posts it twice.
    if reopen:
        gh.api("PATCH", f"repos/{{repo}}/issues/{target['number']}", {"state": "open", "state_reason": "reopened"})
    heading = SIGHTING[1] if reopen else SIGHTING[0]
    gh.api("POST", f"repos/{{repo}}/issues/{target['number']}/comments", {"body": f"{heading}\n\n{text.strip()}\n"})
    return ("reopened" if reopen else "commented on"), target["number"]


def wanted_labels() -> dict[str, tuple[str, str]]:
    wanted = {kind.label: (kind.color, kind.description) for kind in KINDS.values()}
    wanted |= {f"layer:{name}": (LAYER_COLOR, text) for name, text in LAYERS.items()}
    wanted |= {f"area:{name}": (AREA_COLOR, text) for name, text in AREAS.items()}
    return wanted


def ensure_labels(gh, dry_run: bool = False) -> list[str]:
    """Create or update the standard's labels; other labels are left alone."""
    have, page = {}, 1
    while True:
        batch = gh.api("GET", f"repos/{{repo}}/labels?per_page=100&page={page}")
        have |= {label["name"]: label for label in batch}
        if len(batch) < 100:
            break
        page += 1
    done = []
    for name, (color, description) in wanted_labels().items():
        current = have.get(name)
        if current and (current["color"], current.get("description") or "") == (color, description):
            continue
        done.append(("update " if current else "create ") + name)
        if dry_run:
            continue
        if current:
            gh.api("PATCH", f"repos/{{repo}}/labels/{urllib.parse.quote(name, safe='')}",
                   {"color": color, "description": description})
        else:
            gh.api("POST", "repos/{repo}/labels", {"name": name, "color": color, "description": description})
    return done


def audit(gh, fix: bool = False, kind: Kind = FRICTION) -> list[str]:
    """What breaks the standard among the kind's issues; with fix, the labels are set from the
    body. A missing or bad key, a missing layer, or two open issues for one key is left to a person."""
    problems, open_by_key = [], {}
    for issue in friction_issues(gh, kind):
        where = f"#{issue['number']}"
        names = {label["name"] for label in issue.get("labels", [])}
        if closed_duplicate(issue):
            continue
        key, layer = field(issue.get("body"), kind.field), field(issue.get("body"), "Layer")
        try:
            want = set(labels_for(key or "", layer or "", kind))
        except ValueError as error:
            problems.append(f"{where}: {error}")
            continue
        if layer not in LAYERS:
            problems.append(f"{where}: Layer {layer!r} is not one of {', '.join(LAYERS)}")
            continue
        if issue["state"] == "open":
            open_by_key.setdefault(key, []).append(issue["number"])
        scoped = {name for name in names if name.startswith(("area:", "layer:"))}
        extra, missing = scoped - want, want - names
        if not (extra or missing):
            continue
        if fix:
            for name in sorted(extra):
                gh.api("DELETE", f"repos/{{repo}}/issues/{issue['number']}/labels/{urllib.parse.quote(name, safe='')}")
            if missing:
                gh.api("POST", f"repos/{{repo}}/issues/{issue['number']}/labels", {"labels": sorted(missing)})
        else:
            problems.append(f"{where}: labels should add {sorted(missing)} and remove {sorted(extra)}")
    for key, numbers in sorted(open_by_key.items()):
        if len(numbers) > 1:
            problems.append(f"{key}: open in {', '.join(f'#{n}' for n in numbers)}; close the later ones as duplicates")
    return problems


def main(argv=None, gh=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--repo", default=REPO, help=f"OWNER/NAME (default {REPO})")
    kinds = dict(choices=sorted(KINDS), help="friction (default) or health: a finding no check catches yet")
    parser.add_argument("--kind", default="friction", **kinds)
    # Also after the command, as `mise run friction:report -- --kind health …` passes it.
    after = argparse.ArgumentParser(add_help=False)
    after.add_argument("--kind", default=argparse.SUPPRESS, **kinds)
    commands = parser.add_subparsers(dest="command", required=True)
    found = commands.add_parser("find", parents=[after], help="list the issues with this key")
    found.add_argument("key")
    found.add_argument("--similar", action="store_true", help="also search titles and bodies for the slug's words")
    filed = commands.add_parser("report", parents=[after], help="comment on the key's issue, or open one")
    filed.add_argument("--key", required=True, help="AREA/slug, e.g. tools/ci-tools-reinstalls")
    filed.add_argument("--layer", required=True, choices=sorted(LAYERS))
    filed.add_argument("--title", required=True, help="a sentence naming the component and the symptom")
    filed.add_argument("--body-file", required=True, type=Path, help="what happened, evidence, workaround, improvement")
    filed.add_argument("--severity", choices=("critical", "high", "medium", "low", "informational"),
                       help="record the reviewer's severity assessment on this health finding or sighting")
    filed.add_argument("--dry-run", action="store_true")
    labels = commands.add_parser("labels", parents=[after], help="create or update the standard's labels")
    labels.add_argument("--dry-run", action="store_true")
    audited = commands.add_parser("audit", parents=[after], help="check every friction issue against the standard")
    audited.add_argument("--fix", action="store_true", help="set area and layer labels from each body")
    args = parser.parse_args(argv)
    gh = gh or GitHub(args.repo)
    kind = KINDS[args.kind]
    try:
        if args.command == "find":
            check_key(args.key)
            matches = find(gh, args.key, kind)
            for issue in matches:
                print(f"#{issue['number']}\t{issue['state']}\t{sightings(gh, issue)} sighting(s)\t{issue['title']}")
            if args.similar:
                for issue in similar(gh, args.key):
                    print(f"similar #{issue['number']}\t{issue['state']}\t{issue['title']}")
            return 0 if matches else 1
        if args.command == "report":
            if args.severity and kind != KINDS["health"]:
                raise ValueError("--severity applies only to --kind health")
            evidence = args.body_file.read_text(encoding="utf-8")
            if args.severity:
                evidence = f"Severity: {args.severity}\n\n{evidence.strip()}"
            action, number = report(gh, args.key, args.layer, args.title, evidence, args.dry_run, kind)
            print(f"{action} #{number}" if number else action)
            return 0
        if args.command == "labels":
            for line in ensure_labels(gh, args.dry_run):
                print(line)
            return 0
        problems = audit(gh, args.fix, kind)
        for line in problems:
            print(line, file=sys.stderr)
        if not problems:
            print(f"every {kind.label} issue has a key, a layer and their labels; no key is open twice")
        return 1 if problems else 0
    except (ValueError, GitHubError, OSError) as error:
        print(f"friction: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
