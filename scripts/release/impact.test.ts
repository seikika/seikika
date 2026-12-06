import assert from "node:assert/strict";
import test from "node:test";
import {
  impactPlan,
  publicationWaves,
  raise,
  validateGraph,
} from "./impact.ts";
import type { Bump, Edge } from "./impact.ts";

const names = [
  "@example/install",
  "crate",
  "standards",
  "actions/ci",
  "plugin",
  "foreign-runtime",
];
const units = new Map(names.map((n) => [n, n]));
function edge(
  from: string,
  to: string,
  effect: Edge["effect"] = "patch",
): Edge {
  return { from, to, effect, reason: "Consumes the producer." };
}
function plan(edges: Edge[], seeds: [string, Bump][], writers = units) {
  const direct = new Map(seeds);
  return impactPlan({ edges }, writers, direct, [], (floors) => {
    const releases = new Map<string, Bump>();
    for (const [n, b] of seeds) raise(releases, writers.get(n)!, b);
    for (const [n, b] of floors) raise(releases, n, b);
    return releases;
  });
}
test("every directed pair, including reciprocal dependencies and self references", () => {
  for (const from of names)
    for (const to of names) {
      const result = plan(
        from === to ? [edge(from, to)] : [edge(from, to), edge(to, from)],
        [[from, "minor"]],
      );
      assert.equal(result.releases.get(to), from === to ? "minor" : "patch");
      assert.equal(result.releases.get(from), "minor");
      assert.equal(result.releases.size, new Set([from, to]).size);
    }
});
test("diamonds combine floors independent of edge order; verification cannot request a bump", () => {
  const [a, b, c, d, e] = names;
  const edges = [
    edge(a, b),
    edge(a, c),
    edge(b, d, "minor"),
    edge(c, d, "major"),
    edge(d, e, "verify"),
    edge(e, a, "major"),
  ];
  for (const list of [edges, [...edges].reverse()]) {
    const result = plan(list, [[a, "minor"]]);
    assert.equal(result.releases.get(d), "major");
    assert.equal(result.releases.get(a), "minor");
    assert.ok(!result.releases.has(e));
    assert.equal(result.applied.length, 5);
  }
});
test("exhaustive three-node topologies agree with independent transitive closure", () => {
  const nodes = names.slice(0, 3);
  const pairs = nodes.flatMap((a) =>
    nodes.filter((b) => a !== b).map((b) => edge(a, b)),
  );
  for (let mask = 0; mask < 2 ** pairs.length; mask++) {
    const edges = pairs.filter((_, i) => mask & (1 << i));
    for (const seed of nodes) {
      const seen = new Set([seed]),
        stack = [seed];
      while (stack.length) {
        const n = stack.pop()!;
        for (const { from, to } of edges)
          if (from === n && !seen.has(to)) {
            seen.add(to);
            stack.push(to);
          }
      }
      assert.deepEqual(
        new Set(plan(edges, [[seed, "patch"]]).releases.keys()),
        seen,
      );
    }
  }
});
test("co-shipped aliases trigger only their release rules; other nodes stay independent", () => {
  const [a, b, c, d] = names;
  const writers = new Map(units).set(b, a);
  const result = plan(
    [edge(b, c), { ...edge(b, d), on: "release" }],
    [[a, "patch"]],
    writers,
  );
  assert.ok(!result.releases.has(c));
  assert.equal(result.releases.get(d), "patch");
  assert.equal(
    plan([edge(b, c)], [[b, "patch"]], writers).releases.get(c),
    "patch",
  );
});
test("ordering constrains selected work without triggering unrelated releases", () => {
  const [a, b, c] = names;
  const edges = [edge(a, b, "publishAfter"), edge(b, c, "publishAfter")];
  assert.deepEqual(publicationWaves(new Set([a, b, c]), edges), [
    [a],
    [b],
    [c],
  ]);
  assert.deepEqual(plan(edges, [[c, "minor"]]).waves, [[c]]);
  assert.deepEqual(plan(edges, [[c, "minor"]]).order, [edges[1]]);
  assert.throws(
    () => plan([...edges, edge(c, a, "publishAfter")], [[a, "patch"]]),
    /cyclic/,
  );
  assert.throws(
    () => validateGraph({ edges: [edge(a, "unknown")] }, units),
    /unknown/,
  );
  assert.throws(
    () => validateGraph({ edges: [edges[0], edges[0]] }, units),
    /duplicate/,
  );
});
