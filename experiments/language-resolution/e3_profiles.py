"""E3: does every file type in review scope get a profile or an explicit exclusion?

    python3 e3_profiles.py RULES_DIR CHECKOUT PROFILES COVERAGE_JSON OUT_DIR

COVERAGE_JSON is `seikika tools coverage . --format json`, whose `fileTypes` keys are the types
counted (final suffix, or the basename for extensionless files and dotfiles). Review scope is
every tracked file outside the coverage policy's `fileTypeReviewExclude` globs. Each file gets
one outcome:

    dialect      a dialect of its language matches the path
    language     its language's profile applies (tools, standards or a note)
    excluded     an `exclude` entry with a `source` matches
    proposed     an `exclude` entry without a source matches: this experiment's suggestion,
                 which needs the owner's decision
    binary       a binary file (images, archives)
    undecided    none of the above
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path, PurePosixPath

import yaml

from linguist import Linguist, attributes, tracked
from profile import apply_registry, exclusion, prefer


def glob_re(glob: str) -> re.Pattern:
    out, i = "", 0
    while i < len(glob):
        if glob.startswith("**/", i):
            out, i = out + "(?:.*/)?", i + 3
        elif glob.startswith("**", i):
            out, i = out + ".*", i + 2
        elif glob[i] == "*":
            out, i = out + "[^/]*", i + 1
        else:
            out, i = out + re.escape(glob[i]), i + 1
    return re.compile(out + r"\Z")


def any_match(path: str, globs: list[str]) -> bool:
    return any(glob_re(g).match(path) for g in globs)


def file_type(path: str, known: set[str]) -> str:
    """The type key `seikika tools coverage` uses: a known basename (`package.json`, `go.mod`),
    a dotfile's name, else the final suffix, else the basename."""
    name = PurePosixPath(path).name
    if name in known or name.startswith("."):
        return name
    return PurePosixPath(name).suffix or name


def main() -> None:
    ap = argparse.ArgumentParser()
    for a in ("rules", "checkout", "profiles", "coverage", "out"):
        ap.add_argument(a, type=Path)
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)

    prof = yaml.safe_load(a.profiles.read_text())
    ling = Linguist(a.rules)
    apply_registry(ling, prof)
    coverage = json.loads(a.coverage.read_text())
    # A repository with no portal (E6) has no review policy: every tracked file is in scope.
    policy_file = a.checkout / ".seikika/coverage.json"
    policy = json.loads(policy_file.read_text()) if policy_file.is_file() else {}
    out_of_scope = policy.get("fileTypeReviewExclude", [])

    paths = [p for p in tracked(a.checkout) if not any_match(p, out_of_scope)]
    attrs = attributes(a.checkout, paths)
    languages = prof["languages"]
    outcome: dict[str, str] = {}
    lang_of: dict[str, str] = {}
    for p in paths:
        r = prefer(ling.classify(a.checkout, p, attrs.get(p, {})), prof)
        lang_of[p] = r.language or ("(binary)" if r.binary else "(none)")
        ex = exclusion(prof, p, r, any_match)
        lp = languages.get(r.language or "")
        if r.binary:
            outcome[p] = "binary"
        elif lp and any(
            any_match(p, d["files"]) for d in (lp.get("dialects") or {}).values()
        ):
            outcome[p] = "dialect"
        elif ex:
            outcome[p] = "excluded" if ex.get("source") else "proposed"
        elif lp and any(k in lp for k in ("tools", "standards", "note")):
            outcome[p] = "language"
        else:
            outcome[p] = "undecided"

    known = set(coverage["fileTypes"])
    by_type: dict[str, Counter] = defaultdict(Counter)
    examples: dict[str, list[str]] = defaultdict(list)
    for p, o in outcome.items():
        t = file_type(p, known)
        by_type[t][o] += 1
        if o == "undecided" and len(examples[t]) < 3:
            examples[t].append(f"{p} ({lang_of[p]})")
    types = coverage["fileTypes"]
    rows = []
    for t, info in sorted(types.items(), key=lambda kv: -kv[1]["inScope"]):
        if not info["inScope"]:
            continue
        c = by_type.get(t, Counter())
        rows.append(
            {
                "type": t,
                "inScope": info["inScope"],
                **dict(c),
                "undecidedExamples": examples.get(t, []),
            }
        )
    complete = [r for r in rows if not r.get("undecided")]
    sources = Counter()

    def walk(node):
        if isinstance(node, dict):
            if "source" in node:
                sources[str(node["source"]).split(":")[0]] += 1
            for v in node.values():
                walk(v)
        elif isinstance(node, list):
            for v in node:
                walk(v)

    walk(prof)
    undecided_langs = Counter(
        lang_of[p] for p, o in outcome.items() if o == "undecided"
    )
    summary = {
        "filesInScope": len(paths),
        "outcomes": dict(Counter(outcome.values()).most_common()),
        "fileTypesInScope": len(rows),
        "fileTypesComplete": len(complete),
        "fileTypesWithUndecided": [r["type"] for r in rows if r.get("undecided")],
        "rs": next((r for r in rows if r["type"] == ".rs"), None),
        "undecidedByLanguage": dict(undecided_langs.most_common(15)),
        "sourcesCited": dict(sources.most_common()),
        "profiles": {
            "languages": len(languages),
            "dialects": sum(len(v.get("dialects") or {}) for v in languages.values()),
        },
        "rows": rows,
    }
    (a.out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    json.dump({k: v for k, v in summary.items() if k != "rows"}, sys.stdout, indent=2)
    print()
    for r in rows:
        rest = {
            k: v
            for k, v in r.items()
            if k not in ("type", "inScope", "undecidedExamples")
        }
        print(f"{r['type']:16} {r['inScope']:5} {rest} {r['undecidedExamples'][:2]}")


if __name__ == "__main__":
    main()
