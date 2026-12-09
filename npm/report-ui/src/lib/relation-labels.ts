import { fieldLabel } from "./kind-display";

/** A kind's relation labels (`display.relations`, entity-pages.md §4) applied to a page's edges. */

/** Words for each relation by name, `^name` for the inbound side; `false` leaves it off the page. */
export type RelationLabels = Record<string, string | false>;

interface Edge { direction: "incoming" | "outgoing"; relation: string }

/** Resolve words without changing the relation's identity. */
export function relationLabel({ direction, relation }: Edge, labels: RelationLabels | undefined): string | false {
  const label = labels?.[direction === "incoming" ? `^${relation}` : relation];
  return typeof label === "string" || label === false ? label : fieldLabel(relation);
}

/** The labels a relations block was given, if they have the right shape. */
export function blockLabels(params: Record<string, unknown>): RelationLabels | undefined {
  const labels = params.labels;
  if (!labels || typeof labels !== "object" || Array.isArray(labels)) return undefined;
  const entries = Object.entries(labels).filter(([, v]) => typeof v === "string" || v === false);
  return Object.fromEntries(entries) as RelationLabels;
}
