import type { CatalogReport, ReportData } from "../types";

export function lineage(data: Pick<CatalogReport,"sources">, source: string) {
  const path: string[] = [];
  const seen = new Set<string>();
  for (let key: string | undefined = source; key && data.sources?.[key] && !seen.has(key); key = data.sources[key].parent) {
    path.push(key);
    seen.add(key);
  }
  return path.reverse();
}

/** An entity's display name: its title, display name or name, else its id. */
export const entityLabel = (data: Pick<ReportData,"entityOverview"|"entitySources">, id: string) => {
  const fields = data.entityOverview?.[id];
  return String(fields?.title || fields?.displayName || fields?.name || data.entitySources?.[id]?.original || id);
};

export function publications(data: Pick<CatalogReport,"sources">, scope = "") {
  return Object.entries(data.sources ?? {}).filter(([key, s]) =>
    !s.repository && (!scope || key === scope || scope !== "local" && lineage(data, key).includes(scope)));
}
