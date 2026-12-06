/** The entity as a version 2 extension reads it, the same for a page and its blocks. */
import type { CatalogReport } from "../types";

/** Fields from every observation merged, the first source winning, and the view's owner and location. */
export function extensionEntity(data: CatalogReport, id: string) {
  const observed = [data.entities?.[id], ...(data.entityObservations?.[id] ?? []).map(o => o.detail)];
  const fields = Object.assign({}, ...observed.map(d => d?.fields ?? {}).reverse()) as Record<string, unknown>;
  const facts = data.views?.[id];
  return { fields, view: { owner: facts?.owner, location: facts?.location } };
}
