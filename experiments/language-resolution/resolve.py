"""Resolve one path from policy alone: the prototype answer for experiment E4.

    python3 resolve.py RULES_DIR CHECKOUT PROFILES PATH

Prints what a policy-only preflight would say about PATH, which may not exist yet:

- `language` and `dialect`, from the Linguist-order classifier (`linguist.py`) and the profiles;
- `units`, innermost first, and the portal subject each one attaches to (`units.py`);
- `checks`, the profile's tools, each with its run mode and whether preflight could measure it
  now (`lab`, run mode `file`) or takes it from the last full run (`field`);
- `standards`, through the language or dialect and through each unit's subject, with the
  subject's level and failing rules from `.seikika/results.json`, dated by its last commit.

No connector runs. `Context` holds what a long-lived process would load once.
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

import yaml

from e3_profiles import any_match
from linguist import ATTRS, Linguist, Result, tracked
from profile import apply_registry, every_file_tools, exclusion, prefer
from units import discover, owners


class Context:
    def __init__(self, rules: Path, checkout: Path, profiles: Path):
        self.root = checkout
        self.prof = yaml.safe_load(profiles.read_text())
        self.ling = Linguist(rules)
        apply_registry(self.ling, self.prof)
        att = self.prof["attach"]
        paths = tracked(checkout)
        units = discover(checkout, paths, att.get("extra"))
        self.units = [
            u for u in units if not any_match(u.manifest, att.get("exclude", []))
        ]
        baseline = checkout / ".seikika/results.json"
        # A repository with no portal (E6) has no baseline: standing is absent, not an error.
        self.has_baseline = baseline.is_file()
        self.results = (
            json.loads(baseline.read_text())["results"] if self.has_baseline else {}
        )
        self.baseline_date = subprocess.run(
            [
                "git",
                "-C",
                str(checkout),
                "log",
                "-1",
                "--format=%cI",
                "--",
                ".seikika/results.json",
            ],
            capture_output=True,
            text=True,
        ).stdout.strip()

    def attrs(self, path: str) -> dict[str, str]:
        out = subprocess.run(
            ["git", "-C", str(self.root), "check-attr", *ATTRS, "--", path],
            capture_output=True,
            text=True,
        ).stdout
        return {
            line.split(": ")[1]: line.split(": ")[2]
            for line in out.splitlines()
            if line.count(": ") >= 2
        }

    def standing(self, subject: str) -> dict:
        found = {}
        for card, entities in self.results.items():
            if subject in entities:
                e = entities[subject]
                found[card] = {
                    "level": e.get("level"),
                    "failing": e.get("failing", {}),
                    "unknown": e.get("unknown", []),
                }
        return found


def classify(ctx: Context, path: str) -> Result:
    full = ctx.root / path
    if full.is_file():
        return prefer(ctx.ling.classify(ctx.root, path, ctx.attrs(path)), ctx.prof)
    # A prospective path: no content, so only filename and extension can decide.
    got = ctx.ling.by_name.get(full.name) or ctx.ling.by_extension(full.name)
    r = Result(path, got[0] if len(got) == 1 else None, "prospective")
    r.candidates = sorted(got) if len(got) > 1 else []
    return prefer(r, ctx.prof)


def resolve(ctx: Context, path: str) -> dict:
    r = classify(ctx, path)
    profile = ctx.prof["languages"].get(r.language or "", {})
    dialect_name, dialect = next(
        (
            (n, d)
            for n, d in (profile.get("dialects") or {}).items()
            if any_match(path, d["files"])
        ),
        (None, {}),
    )
    excluded = exclusion(ctx.prof, path, r, any_match)
    tools = (
        (profile.get("tools") or [])
        + (dialect.get("tools") or [])
        + every_file_tools(ctx.prof, path)
    )
    checks = [
        {
            "tool": t["tool"],
            "role": t["role"],
            "mode": t["mode"],
            "data": "lab" if t["mode"] == "file" else "field",
        }
        for t in tools
    ]
    std = {**(profile.get("standards") or {})}
    for k, v in (dialect.get("standards") or {}).items():
        std[k] = std.get(k, []) + v
    att = ctx.prof["attach"]
    units, standards = [], []
    innermost = True
    for u in owners(path, ctx.units):
        template = att["units"].get(u.ecosystem)
        subject = template.format(**u.__dict__) if template else None
        units.append({"ecosystem": u.ecosystem, "path": u.path, "subject": subject})
        if subject and not u.root:
            standing = ctx.standing(subject)
            for card, s in standing.items():
                standards.append(
                    {
                        "via": f"unit {u.path}",
                        "subject": subject,
                        "scorecard": card,
                        **s,
                    }
                )
            if innermost and u.ecosystem != "repository":
                # The profile's unit standards for this language, even where the baseline has no row.
                for card in std.get("viaUnit", []):
                    if card not in standing:
                        standards.append(
                            {
                                "via": f"unit {u.path}",
                                "subject": subject,
                                "scorecard": card,
                                "level": None,
                            }
                        )
                innermost = False
    if r.language and att.get("language"):
        slug = "".join(ch for ch in r.language.lower() if ch.isalnum())
        subject = att["language"].format(slug=slug)
        for card, s in ctx.standing(subject).items():
            standards.append(
                {
                    "via": f"language {r.language}",
                    "subject": subject,
                    "scorecard": card,
                    **s,
                }
            )
    for card in std.get("viaLanguage", []):
        if not any(s["scorecard"] == card for s in standards):
            standards.append(
                {
                    "via": f"{'dialect ' + dialect_name if dialect_name else 'language'}",
                    "scorecard": card,
                }
            )
    return {
        "path": path,
        "language": r.language,
        "ambiguous": r.candidates,
        "dialect": dialect_name,
        "excluded": excluded["reason"] if excluded else None,
        "generated": r.generated,
        "units": units,
        "checks": checks,
        "standards": standards,
        "skill": (dialect.get("skill") or profile.get("skill") or {}).get("name"),
        "review": (profile.get("review") or {}).get("checklist")
        or [
            c
            for part in (dialect, profile)
            for c in (part.get("review") or {}).get("checklists", [])
        ]
        or None,
        "baseline": {"file": ".seikika/results.json", "committed": ctx.baseline_date}
        if ctx.has_baseline
        else None,
    }


if __name__ == "__main__":
    rules, checkout, profiles, path = sys.argv[1:5]
    ctx = Context(Path(rules), Path(checkout), Path(profiles))
    print(json.dumps(resolve(ctx, path), indent=2))
