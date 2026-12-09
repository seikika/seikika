"""E1: classify every tracked file of a checkout, then compare with tokei and with GitHub.

    python3 e1_classify.py RULES_DIR CHECKOUT OUT_DIR [--tokei FILE.ndjson] [--github FILE.json]

RULES_DIR holds Linguist's four rule files (see README). `--tokei` is the `source-file` NDJSON
the `builtin:tokei` connector prints with `files: true`; `--github` is the JSON of
`GET /repos/{owner}/{repo}/languages` for the same commit. Writes `files.ndjson` (one result per
file) and `summary.json` to OUT_DIR and prints the summary.
"""

from __future__ import annotations

import argparse
import json
import time
from collections import Counter
from pathlib import Path

from linguist import Linguist, attributes, tracked


def norm(name: str) -> str:
    """Compare tokei and Linguist names case- and punctuation-insensitively."""
    return "".join(ch for ch in name.lower() if ch.isalnum())


# Renames only: tokei and Linguist name the same language differently. Each pair was read from
# both tables. A different classification (JSON against JSON with Comments) is not a rename and
# stays a mismatch.
SAME = {
    ("plaintext", "text"),
    ("sh", "shell"),
    ("bash", "shell"),
    ("jsx", "javascript"),
}


def agree(tokei: str, linguist: str) -> bool:
    t, g = norm(tokei), norm(linguist)
    return t == g or (t, g) in SAME


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("rules", type=Path)
    ap.add_argument("checkout", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--tokei", type=Path)
    ap.add_argument("--github", type=Path)
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)

    start = time.perf_counter()
    ling = Linguist(a.rules)
    loaded = time.perf_counter() - start
    paths = tracked(a.checkout)
    attrs = attributes(a.checkout, paths)
    results = [ling.classify(a.checkout, p, attrs.get(p, {})) for p in paths]
    elapsed = time.perf_counter() - start

    with (a.out / "files.ndjson").open("w") as f:
        for r in results:
            f.write(json.dumps(r.__dict__) + "\n")

    text = [r for r in results if not r.binary]
    strategies = Counter(r.strategy or "none" for r in text)
    unclassified = Counter(
        Path(r.path).suffix or Path(r.path).name for r in text if r.strategy is None
    )
    ambiguous = Counter(
        " | ".join(r.candidates) for r in text if r.strategy == "ambiguous"
    )
    languages = Counter(r.language for r in text if r.language)
    types = Counter(ling.type_of(r.language) for r in text if r.language)
    summary: dict = {
        "checkout": str(a.checkout),
        "files": len(results),
        "binary": len(results) - len(text),
        "seconds": round(elapsed, 2),
        "rulesLoadSeconds": round(loaded, 2),
        "msPerFile": round(1000 * (elapsed - loaded) / max(len(results), 1), 3),
        "badPatterns": ling.bad_patterns,
        "strategies": dict(strategies.most_common()),
        "types": dict(types.most_common()),
        "languages": len(languages),
        "topLanguages": dict(languages.most_common(15)),
        "unclassifiedTop": dict(unclassified.most_common(12)),
        "ambiguous": dict(ambiguous.most_common(10)),
        "generated": sum(r.generated for r in text),
        "vendored": sum(r.vendored for r in text),
        "documentation": sum(r.documentation for r in text),
    }

    if a.tokei:
        tok = {}
        for line in a.tokei.read_text().splitlines():
            rec = json.loads(line)
            if rec.get("kind") == "source-file":
                tok[rec["data"]["path"]] = rec["data"]["name"]
        both = [(r, tok[r.path]) for r in text if r.language and r.path in tok]
        mismatches = Counter(
            f"{t} -> {r.language}" for r, t in both if not agree(t, r.language)
        )
        summary["tokei"] = {
            "trackedFilesTokeiCounts": sum(1 for r in results if r.path in tok),
            "bothClassify": len(both),
            "agree": sum(1 for r, t in both if agree(t, r.language)),
            "onlyLinguist": sum(1 for r in text if r.language and r.path not in tok),
            "onlyLinguistTop": dict(
                Counter(
                    r.language for r in text if r.language and r.path not in tok
                ).most_common(10)
            ),
            "onlyTokei": sum(1 for r in results if not r.language and r.path in tok),
            # Every tracked file tokei lists no record for, classified or not, and how many of
            # those sit under a dot-directory or are dotfiles (tokei's default `hidden: false`).
            "trackedFilesTokeiMisses": len(
                missed := [r for r in results if r.path not in tok]
            ),
            "missesInHiddenPaths": sum(
                1
                for r in missed
                if any(seg.startswith(".") for seg in r.path.split("/"))
            ),
            "mismatchTop": dict(mismatches.most_common(12)),
        }

    if a.github:
        gh = json.loads(a.github.read_text())
        mine: Counter = Counter()
        for r in results:
            if ling.counted(r):
                mine[ling.group_of(r.language)] += (a.checkout / r.path).stat().st_size
        total_gh, total_mine = sum(gh.values()), sum(mine.values())
        rows = []
        for lang in sorted(
            set(gh) | set(mine), key=lambda x: -(gh.get(x, 0) + mine.get(x, 0))
        ):
            rows.append(
                {
                    "language": lang,
                    "githubBytes": gh.get(lang, 0),
                    "prototypeBytes": mine.get(lang, 0),
                    "githubShare": round(100 * gh.get(lang, 0) / total_gh, 2),
                    "prototypeShare": round(100 * mine.get(lang, 0) / total_mine, 2),
                }
            )
        summary["github"] = {
            "languagesGithub": len(gh),
            "languagesPrototype": len(mine),
            "sameSet": set(gh) == set(mine),
            "onlyGithub": sorted(set(gh) - set(mine)),
            "onlyPrototype": sorted(set(mine) - set(gh)),
            "maxShareGap": max(
                abs(r["githubShare"] - r["prototypeShare"]) for r in rows
            ),
            "rows": rows,
        }

    (a.out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps({k: v for k, v in summary.items() if k != "github"}, indent=2))
    if "github" in summary:
        g = summary["github"]
        print(json.dumps({k: v for k, v in g.items() if k != "rows"}, indent=2))
        for r in g["rows"]:
            print(
                f"{r['language']:20} gh {r['githubShare']:6.2f}%  proto {r['prototypeShare']:6.2f}%"
            )


if __name__ == "__main__":
    main()
