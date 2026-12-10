import type { Kind, CatalogReport } from "../types";
import { lineage } from "./explore";

export interface Declaration {
  from: string;
  relation: string;
  to: string;
  many: boolean;
}

/** Find the kind definitions published within a catalog scope. Repositories use their portal's schema. */
export function schemaPublications(data: CatalogReport, scope?: string) {
  const sources = data.sourceKinds ?? {};
  if (scope && data.sources?.[scope]?.repository) {
    const owner = lineage(data, scope).reverse().find(key => Object.hasOwn(sources, key));
    return owner ? [owner] : [];
  }
  return Object.keys(sources).filter(key => !scope || key === scope
    || scope !== "local" && lineage(data, key).includes(scope));
}

/** A declaration belongs to one publication. Include only endpoints present in its model. */
export function schemaDeclarations(kinds: Record<string, Kind>): Declaration[] {
  const edges: Declaration[] = [];
  for (const [from, kind] of Object.entries(kinds)) {
    for (const [relation, target] of Object.entries(kind.relations ?? {})) {
      if (!target || typeof target.many !== "boolean") continue;
      const destinations = Array.isArray(target.to) ? target.to : [target.to];
      for (const to of new Set(destinations)) {
        if (typeof to === "string" && Object.hasOwn(kinds, to)) {
          edges.push({ from, relation, to, many: target.many });
        }
      }
    }
  }
  return edges.sort((a, b) => a.from.localeCompare(b.from) || a.relation.localeCompare(b.relation) || a.to.localeCompare(b.to));
}
