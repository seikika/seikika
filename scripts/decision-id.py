#!/usr/bin/env python3
"""Mint a decision id: ``D`` plus a ULID (ulid/spec).

The id is time-sortable and needs no shared counter, so two agents can each
add a decision without claiming the same number. ``--self-test`` checks the
encoding against oklog/ulid's published vector and checks the decision log. Backfilled ids use a zero
random part; a new id uses 80 bits from ``secrets``.
"""

from __future__ import annotations

import argparse
import re
import secrets
import sys
import time
from pathlib import Path

ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
_INDEX = {c: i for i, c in enumerate(ALPHABET)}

# oklog/ulid TestAlizainCompatibility: unix ms 1469918176385, zero entropy.
VECTOR_MS = 1469918176385
VECTOR = "01ARYZ6S410000000000000000"


def encode(timestamp_ms: int, randomness: bytes) -> str:
    """26-character Crockford ULID. ``randomness`` is 10 bytes (80 bits)."""
    if timestamp_ms < 0 or timestamp_ms >= 2**48:
        raise ValueError(f"timestamp out of range: {timestamp_ms}")
    if len(randomness) != 10:
        raise ValueError("randomness must be 10 bytes")
    value = (timestamp_ms << 80) | int.from_bytes(randomness, "big")
    chars = [ALPHABET[(value >> (shift * 5)) & 31] for shift in range(25, -1, -1)]
    return "".join(chars)


def decode(text: str) -> tuple[int, bytes]:
    """Return ``(timestamp_ms, randomness)`` for a 26-character ULID."""
    raw = text.strip().upper()
    if len(raw) != 26 or any(c not in _INDEX for c in raw):
        raise ValueError(f"not a ULID: {text!r}")
    value = 0
    for char in raw:
        value = (value << 5) | _INDEX[char]
    if value >= 2**128:
        raise ValueError(f"ULID overflows 128 bits: {text!r}")
    return value >> 80, (value & ((1 << 80) - 1)).to_bytes(10, "big")


def new_id(timestamp_ms: int | None = None) -> str:
    """A citation token: ``D`` plus a new ULID."""
    ms = int(time.time() * 1000) if timestamp_ms is None else timestamp_ms
    return "D" + encode(ms, secrets.token_bytes(10))


def backfill_id(unix_seconds: int, offset: int) -> str:
    """A reproducible id for a decision introduced at ``unix_seconds``.

    ``offset`` is the decision's place among those introduced in that same
    second (0 keeps it inside the second; 999 still does). The random part is
    zero, so the id is a pure function of that millisecond.
    """
    if not 0 <= offset < 1000:
        raise ValueError(f"offset must be 0..999, got {offset}")
    return "D" + encode(unix_seconds * 1000 + offset, bytes(10))


def self_test() -> None:
    got = encode(VECTOR_MS, bytes(10))
    if got != VECTOR:
        raise SystemExit(f"vector mismatch: {got} != {VECTOR}")
    ms, rand = decode(VECTOR)
    if ms != VECTOR_MS or rand != bytes(10):
        raise SystemExit(f"decode mismatch: {ms} {rand.hex()}")
    earlier = backfill_id(1_700_000_000, 0)
    later = backfill_id(1_700_000_000, 1)
    if not (earlier < later and earlier.endswith("0" * 16)):
        raise SystemExit(f"backfill order failed: {earlier} {later}")
    minted = new_id()
    body = minted[1:]
    if not (
        minted.startswith("D")
        and len(body) == 26
        and decode(body)[0] > VECTOR_MS
    ):
        raise SystemExit(f"mint failed: {minted}")
    # Two ids from the same millisecond still differ (80 bits, not a counter).
    a, b = new_id(VECTOR_MS), new_id(VECTOR_MS)
    if a == b or not (a.startswith("D01ARYZ6S41") and b.startswith("D01ARYZ6S41")):
        raise SystemExit(f"same-millisecond ids were not independent: {a} {b}")


ROOT = Path(__file__).resolve().parents[1]
DECISIONS = ROOT / "docs/decisions"


def decision_sections(text: str) -> list[str]:
    """Read ATX sections outside fenced examples and HTML comments."""
    lines = []
    fence = ""
    comment = False
    for line in text.splitlines():
        if fence:
            if re.fullmatch(rf" {{0,3}}{fence}{fence[0]}*\s*", line):
                fence = ""
            continue
        if not comment and (opening := re.match(r" {0,3}(`{3,}|~{3,})", line)):
            fence = opening[1]
            continue
        visible = []
        while line:
            chunk, marker, line = line.partition("-->" if comment else "<!--")
            if not comment:
                visible.append(chunk)
            if marker:
                comment = not comment
        lines.append("".join(visible).rstrip())
    return re.split(r"^ {0,3}##[ \t]+", "\n".join(lines), flags=re.MULTILINE)


def valid_outcome(sections: list[str]) -> bool:
    bodies = []
    for part in sections[1:]:
        heading, _, body = part.partition("\n")
        if heading.rstrip(" #") == "Decision Outcome":
            bodies.append(body.strip())
    if len(bodies) != 1:
        return False
    prose = re.sub(r"(?m)^ {0,3}#{1,6}\s+.*$", "", bodies[0]).strip()
    return bool(re.search(r"\w", prose)) and not re.fullmatch(
        r"(?i)[\W_]*(?:tbd|todo|tba|to be determined|what we chose and why)[\W_]*", prose
    )


def check_examples() -> None:
    heading = "## Decision Outcome\n"
    choice = heading + "Use stable identifiers.\n"
    for opening, closing in (("```md", "```"), ("~~~~md", "~~~~"), ("<!--", "-->")):
        example = opening + "\n" + choice + closing + "\n"
        if not valid_outcome(decision_sections(example + choice)):
            raise SystemExit("an example hid the real decision")
        for invalid in (example, heading + example):
            if valid_outcome(decision_sections(invalid)):
                raise SystemExit(f"accepted an example as the decision: {invalid!r}")
    if not valid_outcome(decision_sections(heading + "<!-- note -->Keep<!-- a\nb --> IDs.")):
        raise SystemExit("comments hid the outcome")
    for invalid in (
        "", heading, heading + "**TBD**", heading + "<!-- draft -->",
        heading + "<What we chose and why.>", choice + choice,
        choice + "## Decision Outcome", heading + "<!-- a --> <!-- b\nc -->",
    ):
        if valid_outcome(decision_sections(invalid)):
            raise SystemExit(f"accepted an incomplete decision: {invalid!r}")


def records():
    for path in sorted(DECISIONS.glob("D*.md"), reverse=True):
        text = path.read_text(encoding="utf-8")
        sections = decision_sections(text)
        if not valid_outcome(sections):
            raise SystemExit(f"{path}: expected one nonempty ## Decision Outcome")
        title = re.search(r"^# (.+)$", sections[0], re.MULTILINE)
        if not title:
            raise SystemExit(f"{path}: missing title")
        date = re.search(r"^decided: (\d{4}-\d{2}-\d{2})", sections[0], re.MULTILINE)
        yield path, title[1], date[1] if date else "unknown", [s.splitlines()[0] for s in sections[1:]]


def links(item):
    """Yield (decision IDs, evidence) without assigning sibling cases to an ADR."""
    if "suite" in item or "cases" in item:
        if set(item) != {"suite", "cases"} or not item["suite"] or not item["cases"]:
            raise SystemExit("expected a suite path and named cases")
        for case in item["cases"]:
            required = {"id", "name", "decision", "scope", "statement"}
            if not all(case.get(k) for k in required) or set(case) - required - {"runner", "probe"}:
                raise SystemExit(f"invalid case in {item['suite']}")
            yield [case["decision"]], dict(case, basis="suite", check=item["suite"])
    elif "decisions" in item or "evidence" in item:
        ids = item.get("decisions")
        checks = item.get("evidence")
        if (not isinstance(ids, list) or not ids or len(ids) != len(set(ids))
                or not isinstance(checks, list) or not checks or item["basis"] != "measured"
                or set(item) - {"id", "aliases", "decisions", "evidence", "scope", "statement", "basis"}):
            raise SystemExit(f"invalid shared invariant {item['id']}")
        for check in checks:
            if set(check) - {"check", "name", "runner"} or not check.get("check") or not check.get("name"):
                raise SystemExit(f"invalid selector in {item['id']}")
        yield ids, item
    else:
        key = item["decision"]
        if item["decisionDoc"] != f"docs/decisions/{key}.md":
            raise SystemExit(f"mismatched decision path for {key}")
        yield [key], item


def reference(item, adopted):
    basis = item["basis"]
    if basis in ("measured", "suite"):
        checks = item.get("evidence", [item])
        return ", ".join(
            f"[{basis}]({c['check']}) ``{c['name']}``" +
            (f" via [runner]({c['runner']})" if "runner" in c else "")
            for c in checks
        )
    if basis == "judged":
        return f"[judged]({item['policy']}) `{item['route']}/{item['name']}`"
    target = item["scope"][0]
    if basis == "standard" and item["scope"] != [adopted.get(Path(target).stem)]:
        raise SystemExit(f"{item['id']}: {target} is not the adopted clause")
    return f"[{basis}]({target})"


def evidence():
    """Join guards, direct test cases and dispositions by immutable decision ID."""
    import yaml

    def read(path):
        return yaml.safe_load(path.read_text(encoding="utf-8"))

    standards = ROOT / "standards"
    adopted = {name: read(standards / f"{name}.guide.yaml")["clause"]
               for name in read(standards / "adopted.yaml")}
    reviews = {}
    seen = set()
    for folder in ("guards", "dispositions"):
        for file in sorted((ROOT / ".seikika" / folder).glob("*.yaml")):
            for record in read(file)["records"]:
                for keys, item in links(record):
                    ids = [item["id"], *item.get("aliases", [])]
                    for anchor in ids:
                        if anchor in seen:
                            raise SystemExit(f"{file}: duplicate evidence id {anchor}")
                        seen.add(anchor)
                    ref = reference(item, adopted)
                    label = ", ".join(f"`{anchor}`" for anchor in ids)
                    for key in keys:
                        reviews.setdefault(key, []).append(f"{label} {item['statement']} {ref}")
    return reviews


def check_inventory(ids: set[str], linked: set[str]) -> None:
    # Keep the audited population covered even if removing its last guard
    # would take an older record out of the portal's adoption filter.
    missing = ids - linked
    if missing or linked - ids:
        raise SystemExit(
            f"missing evidence: {sorted(missing)}, missing decisions: {sorted(linked - ids)}"
        )


def check_links() -> None:
    shared = {"id": "pin", "decisions": ["A", "B"], "basis": "measured",
              "evidence": [{"check": "a.rs", "name": "a"}, {"check": "b.rs", "name": "b"}]}
    case = {"id": "only-a", "decision": "A", "name": "a", "scope": ["src"], "statement": "pin"}
    suite = {"suite": "a.rs", "cases": [case]}
    if list(links(shared)) != [(["A", "B"], shared)] or list(links(suite)) != [
        (["A"], dict(case, basis="suite", check="a.rs"))
    ]:
        raise SystemExit("incorrect reverse links")
    for invalid in (dict(shared, decisions=[]), dict(shared, evidence=[]),
                    dict(shared, decisions=["A", "A"]), dict(suite, cases=[])):
        try:
            list(links(invalid))
        except SystemExit:
            continue
        raise SystemExit(f"accepted invalid evidence: {invalid}")
    clause = {"id": "pin", "basis": "standard", "scope": ["standards/pin.yaml"]}
    try:
        reference(clause, {"pin": "verification/standards/pin.yaml"})
    except SystemExit:
        return
    raise SystemExit("accepted a different clause with the same name")


def decision_index():
    """Render Markdown with paths relative to the repository root."""
    reviews = evidence()
    print("# Decisions by date\n")
    print("Sections describe the record. Evidence applies only to its stated scope.\n")
    for path, title, date, sections in records():
        status = ", ".join(reviews.get(path.stem, ["no recorded evidence"]))
        print(f"- {date} [{path.stem}]({path.relative_to(ROOT).as_posix()}) {title}")
        print(f"  — {status}. Sections — {', '.join(sections)}.")


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--index", action="store_true", help="print the decision index as Markdown")
    mode.add_argument(
        "--self-test", action="store_true", help="check ULIDs, outcomes and historical evidence (requires PyYAML)"
    )
    args = parser.parse_args(argv)
    if args.index:
        decision_index()
        return 0
    if args.self_test:
        self_test()
        check_examples()
        check_links()
        ids = {path.stem for path, *_ in records()}
        if not ids:
            raise SystemExit("empty decision log")
        check_inventory(ids, set(evidence()))
        print("ok")
        return 0
    decision = new_id()
    print(decision)
    # stderr, so `id=$(python3 scripts/decision-id.py)` still captures only the id.
    print(
        f"next: write docs/decisions/{decision}.md using the MADR template in docs/decisions/README.md. "
        "Cite a suite case, adopted clause, successor or context in .seikika/dispositions/ or a specific breach in .seikika/guards/.",
        file=sys.stderr,
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
