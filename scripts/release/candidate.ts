import type { Packages, ReleasePlan } from "@changesets/types";
import type { Identity } from "./prerequisites.ts";
import type { Registry } from "./registry.ts";
import { hostedOrder } from "./hosted-order.ts";
import type { Graph, Edge, Bump, impactPlan } from "./impact.ts";

export function candidateRecord(
  graph: Graph,
  units: Map<string, string | null>,
  direct: Map<string, Bump>,
  changedOutputs: string[],
  registry: Registry,
  packages: Packages,
  plan: ReleasePlan,
  impact: ReturnType<typeof impactPlan>,
  native: Edge[],
) {
  const resolvedVersions = Object.fromEntries(
    packages.packages.map(({ packageJson: pkg }) => [
      pkg.name,
      plan.releases.find((r) => r.name === pkg.name)?.newVersion ?? pkg.version,
    ]),
  );
  const identities: Record<string, Identity> = Object.create(null);
  for (const [name, entry] of registry) {
    const version = resolvedVersions[units.get(name)!];
    if (version)
      identities[name] = {
        name,
        version,
        kind:
          entry.kind === "npm" || entry.kind === "pypi"
            ? entry.kind
            : entry.kind === "cargo-crate"
              ? "crate"
              : "tag",
      };
  }
  for (const [artifact, owner] of Object.entries(graph.archiveVersions ?? {})) {
    if (!units.has(artifact) || !identities[owner])
      throw Error("invalid archive version binding: " + artifact);
    identities[artifact] = {
      kind: "archives",
      name: artifact,
      version: identities[owner].version,
    };
  }
  return {
    schemaVersion: 1,
    publishers: graph.checkHostedOrder
      ? hostedOrder(registry, impact.waves.flat(), impact.order, native)
      : undefined,
    requested: Object.fromEntries(direct),
    changedOutputs: changedOutputs,
    versions: Object.fromEntries(
      plan.releases
        .filter((r) => r.type !== "none")
        .map((r) => [r.name, r.newVersion]),
    ),
    units: Object.fromEntries(units),
    resolvedVersions,
    identities,
    work: impact.applied,
    artifacts: impact.waves.flat(),
    prerequisites: impact.order.map(({ from, to }) => ({ from, to })),
    waves: impact.waves,
  };
}
