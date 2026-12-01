import test from "node:test";
import assert from "node:assert/strict";
import type { Edge } from "./impact.ts";
import type { Kind, Registry } from "./registry.ts";
import { hostedOrder } from "./hosted-order.ts";

test("a portable batch rejects unsupported native ordering and interleaved lane writes before publication", () => {
  const registry: Registry = new Map();
  for (const [name, kind] of [
    ["bin", "cargo-crate"],
    ["sdk", "cargo-crate"],
    ["plugin", "plugin"],
    ["wrapper", "npm"],
  ] as [string, Kind][])
    registry.set(name, { kind, path: name, source: "test" });
  const nodes = [...registry.keys(), "distribution/archives", "future"];
  const edge = (from: string, to: string): Edge => ({
    from,
    to,
    effect: "publishAfter",
    reason: "Consumes output.",
  });
  const native = { ...edge("sdk", "bin"), effect: "build" as const };
  const normal = [
    edge("sdk", "bin"),
    edge("bin", "plugin"),
    edge("plugin", "distribution/archives"),
    edge("distribution/archives", "wrapper"),
  ];
  const owners = hostedOrder(registry, nodes, normal, [native]);
  assert.equal(owners.future, undefined);
  assert.equal(owners["distribution/archives"], "portable");
  assert.throws(
    () =>
      hostedOrder(
        registry,
        nodes,
        [...normal, edge("wrapper", "plugin")],
        [native],
      ),
    /interleaved/,
  );
  assert.throws(
    () => hostedOrder(registry, nodes, [edge("bin", "sdk")], [native]),
    /cannot enforce/,
  );
});
