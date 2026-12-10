import type { Registry } from "./registry.ts";
import type { Edge } from "./impact.ts";
import { publicationWaves } from "./impact.ts";

// Constraints of this repository's existing, separately authorized workflows.
// New executors must opt in here before the hosted gate treats their work as local.
export function hostedOrder(
  registry: Registry,
  artifacts: string[],
  order: Edge[],
  cargo: Edge[],
) {
  const stages = new Map<string, number>([
    ["distribution/archives", 2],
    ["distribution/image", 3],
    ["distribution/installers", 3],
  ]);
  const owners = new Map<string, string>(
    [...stages.keys()].map((name) => [name, "portable"]),
  );
  for (const [name, e] of registry) {
    owners.set(name, e.kind === "npm" || e.kind === "pypi" ? e.kind : "portable");
    if (owners.get(name) === "portable") stages.set(name, e.kind === "cargo-crate" ? 0 : 1);
  }
  function cargoOrders(from: string, to: string) {
    const seen = new Set([from]);
    for (const source of seen)
      for (const e of cargo) if (e.from === source) seen.add(e.to);
    return seen.has(to);
  }
  const batches: Edge[] = [];
  for (const e of order) {
    const a = owners.get(e.from),
      b = owners.get(e.to);
    if (a === "portable" && b === "portable" && artifacts.includes(e.from)) {
      const before = stages.get(e.from)!,
        after = stages.get(e.to)!;
      if (
        before >= after &&
        !(before === 0 && after === 0 && cargoOrders(e.from, e.to))
      )
        throw Error(
          "portable workflow cannot enforce this publication order: " +
            e.from +
            " -> " +
            e.to,
        );
    }
    if (a && b && a !== b && artifacts.includes(e.from))
      batches.push({ ...e, from: a, to: b });
  }
  try {
    publicationWaves(new Set(owners.values()), batches);
  } catch {
    throw Error(
      "interleaved publication requires separate publisher stages before this candidate can ship",
    );
  }
  return Object.fromEntries(owners);
}
