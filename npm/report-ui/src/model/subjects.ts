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

/** Follow the actual path, leaf first. A recipient reports on a whole
 * publication, never on the time or authenticity of any one measurement. */
export function publicationTrace(data: Pick<CatalogReport,"sources">, key: string) {
  const sources = data.sources ?? {};
  const path = lineage(data,key).reverse();
  const hops = path.flatMap(id => {
    const row = sources[id];
    if (!row.parent || row.repository) return [];
    const info = row.receipt;
    let status = "unknown";
    if (row.error || info?.status === "unavailable") status = "unavailable";
    else if (info?.status === "stale" || info?.status === "fresh") status = info.status;
    const parent = sources[row.parent];
    return [{
      from:id, to:row.parent, publisher:row.name || row.title, recipient:parent?.name || parent?.title,
      status, asOf:info?.asOf, acceptedAt:info?.acceptedAt, maxStaleness:info?.maxStaleness,
      refreshError:info?.error, error:row.error, transport:info?.transport, commit:info?.commit,
      digest:row.digest, snapshot:row.snapshot, publicationCommit:row.commit,
    }];
  });
  const incomplete = !path.length || !sources[path[path.length-1]]?.local;
  const attention = hops.find(h => h.status === "unavailable") ?? hops.find(h => h.refreshError)
    ?? hops.find(h => h.status === "stale");
  const unknown = incomplete || !hops.length || hops.some(h => h.status === "unknown");
  return { hops, incomplete, attention, unknown, asOf:sources[key]?.receipt?.asOf };
}
export type PublicationTrace = ReturnType<typeof publicationTrace>;

/** The scope picker counts distinct catalog IDs including definitions.
 * An alias visible here and below is counted once, with the direct records. */
export function publicationCounts(data: CatalogReport, key: string) {
  const children = Object.entries(data.sources ?? {}).filter(([,s]) => s.parent === key && !s.repository);
  const tree = new Set(Object.keys(data.sources ?? {}).filter(id =>
    data.sources![id].standardRole !== "issuer" && lineage(data,id).includes(key)));
  const direct = new Set<string>(), inherited = new Set<string>();
  for (const ids of Object.values(data.catalog)) for (const id of ids) {
    const owners = [data.entitySources?.[id]?.source,...(data.entityObservations?.[id] ?? []).map(o => o.source)];
    if (owners.includes(key)) direct.add(id);
    else if (owners.some(owner => owner && tree.has(owner))) inherited.add(id);
  }
  return { direct:direct.size, inherited:inherited.size, children };
}

/** Count publications with a warning on the way up, not checks or failures. */
export function flaggedSources(data: Pick<CatalogReport,"sources">, scope = "") {
  return publications(data,scope).filter(([key,s]) =>
    !s.error && !s.local && publicationTrace(data,key).attention);
}
