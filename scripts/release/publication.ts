import { waitForAvailability } from "./prerequisites.ts";
import type { Edge } from "./impact.ts";
import { publicationWaves } from "./impact.ts";

export type Publication = {
  artifacts: string[];
  prerequisites: Pick<Edge, "from" | "to">[];
};

// Adapters check the exact approved identity (version, source and digest) at the
// destination. Conflicts throw. An absent external prerequisite blocks the run.
export async function publishArtifacts(
  plan: Publication,
  selected: ReadonlySet<string>,
  verified: (name: string) => Promise<boolean>,
  publish: (name: string) => Promise<void>,
  confirm = waitForAvailability,
) {
  const inventory = new Set(plan.artifacts);
  for (const name of selected)
    if (!inventory.has(name)) throw Error("unplanned publication: " + name);
  const edges = plan.prerequisites.map((e) => ({
    ...e,
    effect: "publishAfter" as const,
    reason: "publication prerequisite",
  }));
  const waves = publicationWaves(new Set(selected), edges);
  const checked = new Set<string>();
  async function requireVerified(name: string) {
    if (checked.has(name)) return;
    if (!(await verified(name)))
      throw Error("publication prerequisite unavailable: " + name);
    checked.add(name);
  }
  // Preflight external prerequisites before making any write.
  for (const e of edges)
    if (selected.has(e.to) && !selected.has(e.from))
      await requireVerified(e.from);
  for (const name of selected) if (await verified(name)) checked.add(name);
  for (const wave of waves)
    for (const name of wave) {
      if (checked.has(name)) continue;
      await publish(name);
      // An accepted write can precede visibility on the read endpoint.
      // Only retry an absent identity. A digest collision stops the wave.
      if (!(await confirm(() => verified(name), 10 * 60_000)))
        throw Error("publication accepted but unavailable after 10 minutes: " + name);
      checked.add(name);
    }
}
