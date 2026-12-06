"""Compare the files assessments cite with the files their subject hash covers.

For the data-declared kinds, each repository path cited in a verdict's reason is classed as
`hashed` (the entity's own file or a `hashPaths` field), `declared-unhashed` (a `paths` field the
hash skips) or `undeclared`. See docs/design/inspection-programs.md §6.1, step 4.

Run from the checkout root: python3 experiments/checklist-triage/cited_paths.py
"""

import collections
import glob
import os
import re

import yaml

# kind: (entity files, declared path fields, hashed path fields), as in .seikika/seikika.yaml
KINDS = {
    "sdlc-stage": (".seikika/sdlc/stages/*.yaml", ["docs", "checks", "references"], []),
    "testing-contract": (
        ".seikika/testing/*.yaml",
        ["specification", "implementation", "tests", "fixtures", "ci"],
        ["specification", "implementation", "tests", "fixtures"],
    ),
    "storybook-review": (
        ".seikika/storybook/*.yaml",
        ["guide", "map", "checker", "stories"],
        ["guide", "map", "checker", "stories"],
    ),
}
ROOTS = r"\.seikika|crates|docs|scripts|npm|packages|plugins|examples|experiments|actions|\.github|tests"
PATH = re.compile(r"(?<![\w/.-])((?:" + ROOTS + r")/[\w./*-]+)")


def as_list(value):
    if value is None:
        return []
    return value if isinstance(value, list) else [value]


def norm(path):
    return path.split("#")[0].split(":")[0].rstrip(".,);")


def under(path, roots):
    return any(path == r or path.startswith(r.rstrip("/") + "/") for r in roots)


def load(path):
    with open(path) as file:
        return yaml.safe_load(file)


def records(pattern):
    found = {}
    for file in glob.glob(pattern):
        data = load(file)
        for record in data.get("records", []) if isinstance(data, dict) else data:
            found[record["id"]] = (file, record)
    return found


def classify():
    counts = collections.defaultdict(collections.Counter)
    for kind, (pattern, declared_fields, hashed_fields) in KINDS.items():
        entities = records(pattern)
        for path in glob.glob(
            f".seikika/assessments/*/{kind}/**/*.yaml", recursive=True
        ):
            assessment = load(path)
            entity = entities.get(assessment["entity"].split(":", 1)[1])
            if entity is None:
                continue
            file, record = entity
            hashed = [file] + [
                norm(p) for f in hashed_fields for p in as_list(record.get(f))
            ]
            declared = [
                norm(p) for f in declared_fields for p in as_list(record.get(f))
            ]
            for verdict in assessment.get("verdicts", []):
                for cited in {norm(m) for m in PATH.findall(verdict.get("reason", ""))}:
                    if not os.path.exists(cited):
                        continue
                    if under(cited, hashed):
                        counts[kind]["hashed"] += 1
                    elif under(cited, declared):
                        counts[kind]["declared-unhashed"] += 1
                    else:
                        counts[kind]["undeclared"] += 1
    return counts


if __name__ == "__main__":
    total = collections.Counter()
    for kind, counts in classify().items():
        print(kind, dict(counts))
        total.update(counts)
    print("all", dict(total))
