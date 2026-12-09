"""E7: the built resolver (`seikika resolve`, through seikika-linguist) against E1's Python
prototype and GitHub's languages API, on the same checkout.

    python3 e7_compare.py RULES_DIR CHECKOUT SEIKIKA OUT.json [--github FILE.json] [--portal DIR]

RULES_DIR holds Linguist's rule files as in E1. SEIKIKA is a release `seikika` binary. `--portal`
is relative to CHECKOUT: `seikika resolve` takes the checkout from the portal's location, so copy
the portal into a clean worktree. `--github` is `GET /repos/{owner}/{repo}/languages` for the
checkout's commit. Writes per-file disagreements
and a summary to OUT.json and prints the summary.
"""

from __future__ import annotations

import argparse
import json
import subprocess
from collections import Counter
from pathlib import Path

from linguist import Linguist, attributes, tracked

DETECTABLE = {"programming", "markup"}


def rust(
    seikika: str, checkout: Path, paths: list[str], portal: str
) -> dict[str, dict]:
    out: dict[str, dict] = {}
    for i in range(0, len(paths), 500):
        chunk = paths[i : i + 500]
        run = subprocess.run(
            [seikika, "resolve", *chunk, "--portal", portal],
            cwd=checkout,
            capture_output=True,
            text=True,
            check=True,
        )
        for r in json.loads(run.stdout)["paths"]:
            out[r["path"]] = r
    return out


def shares(rows: dict[str, tuple[str | None, bool, int]]) -> dict[str, float]:
    total = Counter()
    for language, detectable, size in rows.values():
        if language and detectable:
            total[language] += size
    whole = sum(total.values()) or 1
    return {k: round(100 * v / whole, 2) for k, v in total.most_common()}


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("rules", type=Path)
    ap.add_argument("checkout", type=Path)
    ap.add_argument("seikika")
    ap.add_argument("out", type=Path)
    ap.add_argument("--github", type=Path)
    ap.add_argument("--portal", default="missing")
    a = ap.parse_args()

    ling = Linguist(a.rules)
    paths = tracked(a.checkout)
    attrs = attributes(a.checkout, paths)
    proto = {p: ling.classify(a.checkout, p, attrs.get(p, {})) for p in paths}
    built = rust(a.seikika, a.checkout, paths, a.portal)

    same = Counter()
    differ = Counter()
    examples: dict[str, list[str]] = {}
    flags = Counter()
    for p in paths:
        old, new = proto[p], built[p]
        if old.binary or new.get("binary"):
            same["binary" if old.binary == new.get("binary") else "binaryDiffers"] += 1
            continue
        key = "same" if old.language == new.get("language") else "differs"
        same[key] += 1
        if key == "differs":
            pair = f"{old.language} -> {new.get('language')}"
            differ[pair] += 1
            examples.setdefault(pair, []).append(p)
        for flag in ("generated", "vendored", "documentation"):
            if bool(getattr(old, flag)) != bool(new.get(flag)):
                pair = f"{flag}: {bool(getattr(old, flag))} -> {bool(new.get(flag))}"
                flags[pair] += 1
                examples.setdefault(pair, []).append(p)

    def row(
        p: str, lang: str | None, kind: str | None, gen: bool, ven: bool, doc: bool
    ):
        size = (a.checkout / p).stat().st_size
        detectable = kind in DETECTABLE and not (gen or ven or doc)
        return lang, detectable, size

    proto_rows = {
        p: row(
            p,
            r.language,
            ling.type_of(r.language) if r.language else None,
            r.generated,
            r.vendored,
            r.documentation,
        )
        for p, r in proto.items()
        if not r.binary
    }
    built_rows = {
        p: (
            r.get("language"),
            bool(r.get("detectable")),
            (a.checkout / p).stat().st_size,
        )
        for p, r in built.items()
        if not r.get("binary")
    }
    summary: dict = {
        "checkout": str(a.checkout),
        "files": len(paths),
        "agreement": dict(same),
        "languageDifferences": dict(differ.most_common()),
        "examples": {k: v[:5] for k, v in examples.items()},
        "flagDifferences": dict(flags.most_common()),
        "builtStrategies": dict(
            Counter(r.get("strategy") for r in built.values()).most_common()
        ),
        "builtStatuses": dict(
            Counter(r.get("status") for r in built.values()).most_common()
        ),
        "builtAmbiguous": dict(
            Counter(
                " | ".join(r.get("candidates", []))
                for r in built.values()
                if r.get("status") == "ambiguous"
            ).most_common()
        ),
    }
    built_share, proto_share = shares(built_rows), shares(proto_rows)
    summary["shares"] = {"built": built_share, "prototype": proto_share}
    if a.github:
        gh = json.loads(a.github.read_text())
        whole = sum(gh.values())
        gh_share = {k: round(100 * v / whole, 2) for k, v in gh.items()}
        langs = set(gh_share) | set(built_share)
        gaps = {
            k: round(built_share.get(k, 0.0) - gh_share.get(k, 0.0), 2) for k in langs
        }
        summary["github"] = {
            "onlyGithub": sorted(set(gh_share) - set(built_share)),
            "onlyBuilt": sorted(set(built_share) - set(gh_share)),
            "maxShareGap": max((abs(v) for v in gaps.values()), default=0.0),
            "gaps": dict(sorted(gaps.items(), key=lambda kv: -abs(kv[1]))[:8]),
        }
    a.out.write_text(json.dumps(summary, indent=2) + "\n")
    print(
        json.dumps(
            {k: summary[k] for k in summary if k not in ("examples", "shares")},
            indent=2,
        )
    )


if __name__ == "__main__":
    main()
