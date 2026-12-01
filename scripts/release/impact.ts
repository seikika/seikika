// Identities are logical artifact names. Version writers and publishers remain adapters.
export type Bump = "patch" | "minor" | "major";
export type Effect = Bump | "verify" | "build" | "publishAfter";
export type Edge = {
  from: string;
  to: string;
  effect: Effect;
  reason: string;
  on?: "change" | "release";
};
export type Graph = {
  inputs?: string[];
  cargoDependencies?: boolean;
  checkHostedOrder?: boolean;
  builtinConnectors?: Record<string, string>;
  outputs?: Record<string, string>;
  // Unversioned distribution outputs can inherit a published identity.
  archiveVersions?: Record<string, string>;
  edges: Edge[];
};
export const rank = { none: 0, patch: 1, minor: 2, major: 3 };
export function raise(map: Map<string, Bump>, name: string, bump: Bump) {
  const before = map.get(name);
  if (before && rank[before] >= rank[bump]) return false;
  map.set(name, bump);
  return true;
}

// A null unit means a build input or deliverable with no manifest version.
export function validateGraph(graph: Graph, units: Map<string, string | null>) {
  if (!Array.isArray(graph.edges)) throw Error("expected release graph edges");
  for (const name of units.keys())
    if (!name || /[\u0000-\u001f\u007f]/.test(name))
      throw Error("invalid release graph node name");
  const seen = new Set<string>();
  for (const edge of graph.edges) {
    const { from, to, effect, reason, on = "change" } = edge;
    if (!units.has(from) || !units.has(to))
      throw Error("unknown release graph endpoint: " + from + " -> " + to);
    if (
      !["patch", "minor", "major", "build", "verify", "publishAfter"].includes(
        effect,
      ) ||
      !["change", "release"].includes(on) ||
      typeof reason !== "string" ||
      !reason.trim() ||
      /[\r\n]/.test(reason) ||
      (effect === "publishAfter" && edge.on !== undefined)
    )
      throw Error("invalid release graph edge: " + from + " -> " + to);
    if (["patch", "minor", "major"].includes(effect) && !units.get(to))
      throw Error("version bump needs a versioned target: " + to);
    if (on === "release" && !units.get(from))
      throw Error("release trigger needs a versioned source: " + from);
    const key = JSON.stringify([from, to, effect, on]);
    if (seen.has(key)) throw Error("duplicate release graph edge: " + key);
    seen.add(key);
  }
  publicationWaves(new Set(units.keys()), graph.edges);
}

// Only scheduling constraints must form a DAG. Impact cycles converge by maximum bump.
export function publicationWaves(selected: Set<string>, edges: Edge[]) {
  const remaining = new Map(
    [...selected].map((name) => [name, new Set<string>()]),
  );
  for (const { from, to, effect } of edges)
    if (effect === "publishAfter" && selected.has(from))
      remaining.get(to)?.add(from);
  const waves: string[][] = [];
  while (remaining.size) {
    const ready = [...remaining]
      .filter(([, deps]) => !deps.size)
      .map(([name]) => name)
      .sort();
    if (!ready.length)
      throw Error(
        "cyclic publication prerequisites: " +
          [...remaining.keys()].sort().join(", "),
      );
    waves.push(ready);
    for (const name of ready) remaining.delete(name);
    for (const pending of remaining.values())
      for (const name of ready) pending.delete(name);
  }
  return waves;
}

export function impactPlan(
  graph: Graph,
  units: Map<string, string | null>,
  direct: Map<string, Bump>,
  changedOutputs: string[],
  native: (floors: Map<string, Bump>) => Map<string, Bump>,
) {
  validateGraph(graph, units);
  const active = new Set([...direct.keys(), ...changedOutputs]);
  const floors = new Map<string, Bump>();
  const applied = new Set<Edge>();
  const builds = new Set<string>();
  let releases: Map<string, Bump>;
  let dirty: boolean;
  do {
    releases = native(floors);
    for (const name of releases.keys()) active.add(name);
    dirty = false;
    for (const edge of graph.edges) {
      if (edge.effect === "publishAfter") continue;
      const enabled =
        edge.on === "release"
          ? releases.has(units.get(edge.from)!)
          : active.has(edge.from);
      if (!enabled) continue;
      applied.add(edge);
      if (edge.effect === "verify") continue;
      if (!active.has(edge.to)) {
        active.add(edge.to);
        dirty = true;
      }
      if (edge.effect === "build") builds.add(edge.to);
      else if (
        rank[releases.get(units.get(edge.to)!) ?? "none"] < rank[edge.effect] &&
        raise(floors, units.get(edge.to)!, edge.effect)
      )
        dirty = true;
    }
  } while (dirty);
  const selected = new Set(builds);
  for (const [name, unit] of units)
    if (unit && releases.has(unit)) selected.add(name);
  const order = graph.edges.filter(
    (e) => e.effect === "publishAfter" && selected.has(e.to),
  );
  return {
    floors,
    releases,
    applied: [...applied],
    builds,
    order,
    waves: publicationWaves(selected, order),
  };
}
