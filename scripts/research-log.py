#!/usr/bin/env python3
"""Add and check research log entries: one file per entry in docs/research-log/.

``new "Title"`` writes ``docs/research-log/<today>-<slug>.md`` with its front matter and prints the
path. ``check`` fails when the log is not one file per entry: a ``docs/research-log.md`` exists
again, a filename is not ``YYYY-MM-DD-slug.md``, the front matter's ``date`` differs from the
filename, an entry has no single ``# Title``, or a relative link does not resolve. CI runs
``check`` (D01M94B8SPAKTTEG6RPF0DBZXRV).
"""

from __future__ import annotations

import argparse
import datetime
import re
import sys
import unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOG = Path("docs/research-log")
MONOLITH = Path("docs/research-log.md")
# Pages that describe the log rather than record one piece of work. They have no date.
REFERENCE = {"README.md", "environment.md", "primary-sources.md", "rerun.md"}
NAME = re.compile(r"^(\d{4}-\d{2}-\d{2})-[a-z0-9]+(?:-[a-z0-9]+)*\.md$")
KEYS = {"date": re.compile(r"^\d{4}-\d{2}-\d{2}$"), "pr": re.compile(r"^[1-9]\d*$"),
        "commit": re.compile(r"^[0-9a-f]{7,40}$")}
LINK = re.compile(r"\[[^\]]*\]\(([^)\s]+)\)")
FENCE = re.compile(r"^(```|~~~)")


def slugify(title: str, limit: int = 64) -> str:
    """Lowercase ASCII words joined by hyphens, cut at a word boundary."""
    text = unicodedata.normalize("NFKD", title).encode("ascii", "ignore").decode()
    text = re.sub(r"[`'’]", "", text).lower()
    text = re.sub(r"[^a-z0-9]+", "-", text).strip("-")
    if len(text) > limit:
        text = text[:limit].rsplit("-", 1)[0]
    return text


def front_matter(lines: list[str]) -> tuple[dict[str, str], int] | None:
    """The ``key: value`` pairs between the opening and closing ``---``, and the next line."""
    if not lines or lines[0] != "---":
        return None
    fields: dict[str, str] = {}
    for i, line in enumerate(lines[1:], 1):
        if line == "---":
            return fields, i + 1
        key, sep, value = line.partition(":")
        if not sep:
            return None
        fields[key.strip()] = value.strip()
    return None


def unfenced(lines: list[str]) -> list[str]:
    """The lines outside fenced code blocks, where a ``#`` is a comment, not a heading."""
    kept, fenced = [], False
    for line in lines:
        if FENCE.match(line):
            fenced = not fenced
        elif not fenced:
            kept.append(line)
    return kept


def broken_links(path: Path, lines: list[str]) -> list[str]:
    """Relative link targets in ``path`` that name no file or directory."""
    broken = []
    for line in unfenced(lines):
        for target in LINK.findall(re.sub(r"`[^`]*`", "", line)):
            if re.match(r"[a-z][a-z0-9+.-]*:|#|/", target):
                continue
            if not (path.parent / target.split("#", 1)[0]).exists():
                broken.append(target)
    return broken


def check(root: Path) -> list[str]:
    """Every way the log at ``root`` differs from one file per entry, one line each."""
    problems = []
    if (root / MONOLITH).exists():
        problems.append(f"research-log.single-file: {MONOLITH} exists; add an entry to {LOG}/ "
                        "with `python3 scripts/research-log.py new TITLE` instead")
    log = root / LOG
    if not log.is_dir():
        return [*problems, f"research-log.missing: {LOG}/ is not a directory"]
    for path in sorted(log.iterdir()):
        rel = path.relative_to(root)
        if path.name in REFERENCE:
            lines = path.read_text(encoding="utf-8").splitlines()
            problems += [f"research-log.link: {rel}: {t} does not resolve"
                         for t in broken_links(path, lines)]
            continue
        match = NAME.match(path.name)
        if not match or not path.is_file():
            problems.append(f"research-log.name: {rel}: name an entry YYYY-MM-DD-slug.md")
            continue
        lines = path.read_text(encoding="utf-8").splitlines()
        parsed = front_matter(lines)
        if parsed is None:
            problems.append(f"research-log.front-matter: {rel}: start with ---, date: and ---")
            continue
        fields, body = parsed
        for key, value in fields.items():
            if key not in KEYS:
                problems.append(f"research-log.front-matter: {rel}: unknown key {key!r} "
                                f"(allowed: {', '.join(KEYS)})")
            elif not KEYS[key].match(value):
                problems.append(f"research-log.front-matter: {rel}: {key}: {value!r} is malformed")
        if fields.get("date") != match.group(1):
            problems.append(f"research-log.date: {rel}: date: must be {match.group(1)}, "
                            "the date its name starts with")
        text = [line for line in lines[body:] if line.strip()]
        titles = [line for line in unfenced(lines[body:]) if line.startswith("# ")]
        if not text or not text[0].startswith("# ") or len(titles) != 1:
            problems.append(f"research-log.title: {rel}: put one `# Title` after the front matter")
        problems += [f"research-log.link: {rel}: {t} does not resolve"
                     for t in broken_links(path, lines)]
    return problems


def new(root: Path, title: str, date: str, pr: int | None) -> Path:
    """Write an empty entry for ``title`` and return its path."""
    slug = slugify(title)
    if not slug:
        raise SystemExit("the title needs at least one letter or digit")
    path = root / LOG / f"{date}-{slug}.md"
    if path.exists():
        raise SystemExit(f"{path.relative_to(root)} exists: add to it or choose another title")
    fields = [f"date: {date}"] + ([f"pr: {pr}"] if pr else [])
    path.write_text("---\n" + "\n".join(fields) + f"\n---\n\n# {title}\n\n", encoding="utf-8")
    return path


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    add = sub.add_parser("new", help="write a new entry and print its path")
    add.add_argument("title")
    add.add_argument("--date", default=datetime.datetime.now(datetime.UTC).date().isoformat(),
                     help="the day the work was done (default: today)")
    add.add_argument("--pr", type=int, help="the pull request, once it has a number")
    sub.add_parser("check", help="fail if the log is not one well-formed file per entry")
    args = parser.parse_args()
    if args.command == "new":
        if not KEYS["date"].match(args.date):
            parser.error("--date is YYYY-MM-DD")
        print(new(ROOT, args.title, args.date, args.pr).relative_to(ROOT))
        return 0
    problems = check(ROOT)
    for problem in problems:
        print(problem, file=sys.stderr)
    if not problems:
        count = sum(1 for p in (ROOT / LOG).iterdir() if p.name not in REFERENCE)
        print(f"ok      {LOG}/: {count} entries")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
