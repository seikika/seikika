"""Compare two data trees using an independently selected reference and prior policy."""

import csv
from hashlib import sha256
import json
from pathlib import Path
import runpy
import sys


def read_tree(root, ref):
    path = root / "standards"
    if path.is_symlink() or any(p.is_symlink() for p in path.rglob("*")):
        raise ValueError("use regular files in a trusted checkout")
    with (path / "inventory.tsv").open() as stream:
        header, *entries = csv.reader(stream, delimiter="\t")
    slugs = {e[0] for e in entries}
    files = {
        p.relative_to(path).as_posix()
        for p in path.rglob("*")
        if p.suffix in {".yaml", ".yml"}
    }
    if (
        header != ["clause", "mode", "evidence"]
        or len(entries) != len(slugs)
        or files != {f"{n}.yaml" for n in slugs}
    ):
        raise ValueError("invalid adoption inventory")
    vectors = ref["read_json"]((path / "vectors.json").read_bytes())
    if {v[0] for v in vectors} != slugs:
        raise ValueError("example inventory differs")
    clauses = {}
    for slug, mode, contract in entries:
        raw = (path / (slug + ".yaml")).read_bytes()
        doc = ref["load_clause"](raw)
        if (
            doc["id"] in clauses
            or doc["evidence"] != contract
            or mode not in ("gate", "report", "review")
        ):
            raise ValueError(f"invalid adoption for {slug}")
        examples = [(facts, status) for n, facts, status in vectors if n == slug]
        if any(
            not ref["valid_facts"](facts) or status not in ("pass", "fail", "unknown")
            for facts, status in examples
        ):
            raise ValueError(f"invalid examples for {slug}")
        clauses[doc["id"]] = dict(
            doc,
            slug=slug,
            mode=mode,
            edition=sha256(raw).hexdigest(),
            examples=examples,
        )
    return clauses


def compare(base, candidate, ref):
    # Both readers come from the selected trusted checkout, never the data trees.
    impact = Path(ref["__file__"]).resolve().with_name("impact.py")
    semantic_diff = runpy.run_path(str(impact))["compare"]
    before, after = (read_tree(d, ref) for d in (base, candidate))
    prior = next(c for c in before.values() if c["slug"] == "behavior")
    pin = (base / "standards/behavior.sha256").read_text().strip()
    if prior["edition"] != pin or prior["mode"] != "gate":
        raise ValueError("untrusted baseline")
    changes = []
    rejected = []
    for key in sorted(before.keys() | after.keys()):
        old, new = before.get(key), after.get(key)
        if new:
            observations, _ = ref["measure"](new["require"], new["examples"])
            if ref["decide"](prior["require"], observations) != "pass":
                rejected.append(new["slug"])
        if json.dumps(old, sort_keys=True) == json.dumps(new, sort_keys=True):
            continue
        delta = dict(id=key, before=old, after=new, replay=[])
        if old and new:
            delta["semantics"] = semantic_diff(old, new)
            if old["evidence"] != new["evidence"]:
                delta["recollect"] = True
            else:
                for row in delta["semantics"]["counterexamples"]:
                    for side, edition in (("previous", old), ("proposed", new)):
                        if ref["decide"](edition["require"], row["facts"]) != row[side]:
                            raise ValueError(f"invalid semantic counterexample for {key}")
                seen = set()
                for facts, _ in old["examples"] + new["examples"]:
                    a, b = (ref["decide"](r["require"], facts) for r in (old, new))
                    diff = dict(facts=facts, previous=a, proposed=b)
                    # Python object equality would collapse true and 1.
                    identity = json.dumps(facts, sort_keys=True)
                    if a != b and identity not in seen:
                        seen.add(identity)
                        delta["replay"].append(diff)
        changes.append(delta)
    if prior["id"] not in after or after[prior["id"]]["mode"] != "gate":
        rejected.append("missing governing gate")
    return dict(previous_policy=pin, changes=changes, prior_policy_rejections=rejected)


if __name__ == "__main__":
    shadow = sys.argv[1:2] == ["--shadow"]
    args = sys.argv[2:] if shadow else sys.argv[1:]
    if len(args) != 3:
        raise SystemExit(
            "usage: amendment.py [--shadow] TRUSTED_BASE CANDIDATE TRUSTED_REFERENCE.py"
        )
    result = compare(Path(args[0]), Path(args[1]), runpy.run_path(args[2]))
    try:
        if shadow:
            script = Path(__file__).resolve().parents[1] / "assurance/shadow.py"
            result["shadow"] = runpy.run_path(str(script))["trial"](result)
    finally:
        # Preserve the original policy evidence even if the trial fails.
        print(json.dumps(result, indent=2))
    if result["prior_policy_rejections"]:
        raise SystemExit("Candidate fails the previous behavior policy")
    if result["changes"]:
        print("Independent approval needed for adoption changes.", file=sys.stderr)
