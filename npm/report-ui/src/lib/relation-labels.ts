import { fieldLabel } from "./kind-display";

/** A kind's relation labels (`display.relations`, entity-pages.md §4) applied to a page's edges. */

/** Words for each relation by name, `^name` for the inbound side; `false` leaves it off the page. */
export type RelationLabels = Record<string, string | false>;

interface Edge { direction: "incoming" | "outgoing"; relation: string }

/** The edges a page shows: hidden relations dropped, labelled ones renamed, and the rest named
 * in words from their field (`exercisesCommand` reads "Exercises command"). */
export function labelEdges<E extends Edge>(edges: E[], labels: RelationLabels | undefined): E[] {
  return edges.flatMap(edge => {
    const label = labels?.[edge.direction === "incoming" ? `^${edge.relation}` : edge.relation];
    if (label === false) return [];
    return [{ ...edge, relation: typeof label === "string" ? label : fieldLabel(edge.relation) }];
  });
}

/** The labels a relations block was given, if they have the right shape. */
export function blockLabels(params: Record<string, unknown>): RelationLabels | undefined {
  const labels = params.labels;
  if (!labels || typeof labels !== "object" || Array.isArray(labels)) return undefined;
  const entries = Object.entries(labels).filter(([, v]) => typeof v === "string" || v === false);
  return Object.fromEntries(entries) as RelationLabels;
}
