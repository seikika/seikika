"""Explain a path or its reverse impact at a published generation. Local trusted files only."""

import argparse
from collections import defaultdict, deque
from pathlib import Path

from refresh import HOST, check, decode, encode, health, latest, load_plans, store


def version(db, generation=None):
    """Roll back the bounded change log without changing the database."""
    current = latest(db)[1]
    check(current, "empty history")
    vertices, links, findings = (
        set(current[k]) for k in ("records", "links", "findings")
    )
    for seq, text in db.execute(
        "SELECT id,delta FROM attempts WHERE status='published' ORDER BY id DESC"
    ):
        if generation in (None, seq):
            return seq, vertices, links, findings
        delta = decode(text)
        for values, added, removed in (
            (vertices, "newRecords", "removed"),
            (links, "newLinks", "removedLinks"),
            (findings, "added", "noLongerObserved"),
        ):
            values.difference_update(delta[added])
            values.update(delta[removed])
    raise ValueError("generation unavailable")


def paths(vertices, links, start, *, reverse=False, depth=6, joins=(), limit=16384):
    """Breadth first, one deterministic shortest explanation per reachable identity."""
    check(
        start in vertices and type(depth) is int and 1 <= depth <= 32, "invalid query"
    )
    adjacency = defaultdict(set)

    def add(source, label, target):
        check(source in vertices and target in vertices, "missing endpoint")
        if reverse:
            source, target = target, source
        adjacency[source].add((label, target))

    for text in links:
        add(*decode(text))
    for pair in joins:
        check(
            isinstance(pair, list) and len(pair) == 2 and pair[0] != pair[1],
            "invalid link",
        )
        add(pair[0], "operator-link", pair[1])
    result = {}
    queue = deque([(start, [])])
    while queue:
        source, walk = queue.popleft()
        if len(walk) >= depth:
            continue
        for label, target in sorted(adjacency[source]):
            limit -= 1
            check(limit >= 0, "query budget exceeded")
            if target == start or target in result:
                continue
            result[target] = [*walk, [source, label, target]]
            queue.append((target, result[target]))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state", type=Path, required=True)
    parser.add_argument("--plan", type=Path, action="append", required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--links", type=Path)
    parser.add_argument("--generation", type=int)
    parser.add_argument("--impact", action="store_true")
    parser.add_argument("--depth", type=int, default=6)
    parser.add_argument("start")
    args = parser.parse_args()
    try:
        with store(args.state) as db:
            health(db, load_plans(args.plan))
            seq, vertices, links, findings = version(db, args.generation)
        joins = decode(args.links.read_bytes()) if args.links else []
        check(isinstance(joins, list), "expected links")
        walks = paths(
            vertices,
            links,
            args.start,
            reverse=args.impact,
            depth=args.depth,
            joins=joins,
        )
        reached = {args.start, *walks}
        related = [row for row in map(decode, sorted(findings)) if row[2] in reached]
        HOST["publish"](
            args.out,
            dict(
                generation=seq,
                reverse=args.impact,
                start=args.start,
                paths=walks,
                findings=related,
                operatorLinks=joins,
            ),
        )
        print(encode(dict(generation=seq, reached=len(walks))))
    except Exception:
        print(encode(dict(status="unknown")))
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
